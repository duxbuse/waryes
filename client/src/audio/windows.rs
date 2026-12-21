//! WinMM output on the existing audio worker. The default playback device
//! consumes three 10 ms blocks and wakes the writer as each one finishes.
use super::{BLOCK, RATE};
use std::{
    ffi::c_void,
    io::{self, Write},
    ptr::{null, null_mut},
};

type Handle = *mut c_void;
const WAVE_MAPPER: u32 = u32::MAX;
const CALLBACK_EVENT: u32 = 0x50000;
const WAVERR_STILLPLAYING: u32 = 33;
const HEADER_SIZE: u32 = size_of::<Header>() as u32;

// WAVEFORMATEX and WAVEHDR from mmeapi.h. All samples are s16le stereo.
#[repr(C, packed)]
struct Format {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_per_second: u32,
    alignment: u16,
    bits: u16,
    extra: u16,
}

const PCM: Format = Format {
    tag: 1,
    channels: 2,
    rate: RATE as u32,
    bytes_per_second: RATE as u32 * 4,
    alignment: 4,
    bits: 16,
    extra: 0,
};

#[repr(C)]
#[derive(Default)]
struct Header {
    data: *mut u8,
    length: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut Header,
    reserved: usize,
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn waveOutOpen(
        device: *mut Handle,
        id: u32,
        format: *const Format,
        event: usize,
        user: usize,
        flags: u32,
    ) -> u32;
    fn waveOutPrepareHeader(device: Handle, header: *mut Header, size: u32) -> u32;
    fn waveOutWrite(device: Handle, header: *mut Header, size: u32) -> u32;
    fn waveOutUnprepareHeader(device: Handle, header: *mut Header, size: u32) -> u32;
    fn waveOutReset(device: Handle) -> u32;
    fn waveOutClose(device: Handle) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateEventW(security: *const c_void, manual: i32, initial: i32, name: *const u16)
    -> Handle;
    fn WaitForSingleObject(event: Handle, ms: u32) -> u32;
    fn CloseHandle(handle: Handle) -> i32;
}

#[repr(C)]
struct Block {
    header: Header,
    data: [u8; BLOCK * 4],
}

pub(super) struct Device {
    device: Handle,
    event: Handle,
    // WinMM can mutate queued headers asynchronously. Keep stable raw
    // allocations and borrow a block only after unpreparing its header.
    blocks: [*mut Block; 3],
}

impl Device {
    pub(super) fn open() -> Option<Self> {
        let mut device = null_mut();
        // SAFETY: unnamed auto-reset event, no callback into Rust. The
        // event remains open until the output device is closed.
        let event = unsafe { CreateEventW(null(), 0, 0, null()) };
        if event.is_null() {
            return None;
        }
        // SAFETY: the destination and format are valid for this call.
        unsafe {
            if waveOutOpen(
                &mut device,
                WAVE_MAPPER,
                &PCM,
                event as usize,
                0,
                CALLBACK_EVENT,
            ) != 0
            {
                CloseHandle(event);
                return None;
            }
        }
        Some(Self {
            device,
            event,
            blocks: [null_mut(); 3],
        })
    }

    fn next_block(&mut self) -> io::Result<*mut Block> {
        let block = self.blocks[0];
        if block.is_null() {
            self.blocks[0] = Box::into_raw(Box::new(Block {
                header: Header::default(),
                data: [0; BLOCK * 4],
            }));
            return Ok(self.blocks[0]);
        }
        // SAFETY: header is the first field of a live, stable Block. A
        // wakeup can refer to another block, so only a successful unprepare
        // grants access to this allocation.
        unsafe {
            loop {
                match waveOutUnprepareHeader(self.device, block.cast(), HEADER_SIZE) {
                    0 => return Ok(block),
                    WAVERR_STILLPLAYING if WaitForSingleObject(self.event, 500) == 0 => (),
                    _ => return Err(io::ErrorKind::BrokenPipe.into()),
                }
            }
        }
    }
}

impl Write for Device {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() != BLOCK * 4 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let block = self.next_block()?;
        // SAFETY: the device has returned this block. Its header and PCM
        // remain at these addresses until the next successful unprepare.
        unsafe {
            (*block).data.copy_from_slice(bytes);
            (*block).header = Header {
                data: (*block).data.as_mut_ptr(),
                length: bytes.len() as u32,
                ..Header::default()
            };
            if waveOutPrepareHeader(self.device, block.cast(), HEADER_SIZE) != 0
                || waveOutWrite(self.device, block.cast(), HEADER_SIZE) != 0
            {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
        }
        self.blocks.rotate_left(1);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: reset returns all pending blocks. If a failing driver
        // still owns a block, never free it out from under the driver.
        unsafe {
            waveOutReset(self.device);
            for block in self.blocks {
                if !block.is_null()
                    && waveOutUnprepareHeader(self.device, block.cast(), HEADER_SIZE) == 0
                {
                    drop(Box::from_raw(block));
                }
            }
            if waveOutClose(self.device) == 0 {
                CloseHandle(self.event);
            }
        }
    }
}

#[test]
fn output_matches_the_winmm_abi_and_the_mixer() {
    assert_eq!(size_of::<Format>(), 18);
    assert_eq!(
        size_of::<Header>(),
        if cfg!(target_pointer_width = "64") {
            48
        } else {
            32
        }
    );
    assert_eq!(
        size_of::<Block>() - size_of::<Header>(),
        PCM.bytes_per_second as usize / 100
    );
}
