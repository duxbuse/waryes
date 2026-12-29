import unittest
from pathlib import Path
import tempfile
import numpy as np
import soundfile as sf
from master import pitch, prepare, process


class RecordingTests(unittest.TestCase):
    def test_selected_end_point_cuts_a_spurious_second_utterance(self):
        with tempfile.TemporaryDirectory() as folder:
            raw = Path(folder) / "test.wav"
            output = raw.with_suffix(".ogg")
            sf.write(raw, np.sin(np.arange(96000) * 132 * 2 * np.pi / 48000), 48000)
            process(raw, output, end_ms=750)
            self.assertAlmostEqual(sf.info(output).duration, .75, delta=.01)

    def test_silence_cannot_be_packaged(self):
        with self.assertRaises(ValueError):
            prepare(np.zeros(48000))

    def test_trims_dead_air_without_clipping_or_pitch_shift(self):
        x = np.arange(48000) / 48000
        voice = np.sin(2 * np.pi * 132 * x) + 0.7 * np.sin(2 * np.pi * 264 * x)
        processed = prepare(np.pad(voice, 48000))
        self.assertLess(abs(processed).max(), 0.93)
        self.assertTrue(24000 <= len(processed) < 30000)
        self.assertAlmostEqual(pitch(voice), 132, delta=3)
