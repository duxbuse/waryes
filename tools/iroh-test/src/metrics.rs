fn percentile(samples: &[u64], p: usize) -> Option<u64> {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    sorted
        .get((sorted.len() * p).div_ceil(100).saturating_sub(1))
        .copied()
}

use crate::Mode;
use serde::Serialize;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Path {
    Direct,
    Relay,
    Unknown,
}

#[derive(Serialize)]
pub struct Change {
    pub at_ms: u64,
    pub path: Path,
}

#[derive(Serialize)]
pub struct Report {
    pub mode: Mode,
    pub self_test: bool,
    pub host_relay: Option<String>,
    pub path_changes: Vec<Change>,
    pub phases: Vec<Phase>,
    pub stopped_on_rate_limit: bool,
    pub host_rate_limited_connections: u64,
    pub guest_rate_limited_connections: u64,
    pub elapsed_ms: u64,
}

#[derive(Serialize)]
pub struct Phase {
    pub name: &'static str,
    pub target_bytes_per_second: usize,
    pub frames: usize,
    pub direct: usize,
    pub relayed: usize,
    pub unknown: usize,
    pub rtt_p50_ms: f64,
    pub rtt_p95_ms: f64,
    pub rtt_max_ms: f64,
    pub guest_max_gap_ms: f64,
    pub guest_gaps_over_250_ms: usize,
}

#[derive(Default)]
pub struct Samples {
    pub rtt_us: Vec<u64>,
    pub gaps_us: Vec<u64>,
    pub paths: Vec<Path>,
}

impl Samples {
    pub fn summary(&self, name: &'static str, bytes_per_frame: usize) -> Phase {
        let ms = |values: &[u64], rank| percentile(values, rank).unwrap_or(0) as f64 / 1000.;
        let count = |route| self.paths.iter().filter(|&&p| p == route).count();
        Phase {
            name,
            target_bytes_per_second: bytes_per_frame * 10,
            frames: self.rtt_us.len(),
            direct: count(Path::Direct),
            relayed: count(Path::Relay),
            unknown: count(Path::Unknown),
            rtt_p50_ms: ms(&self.rtt_us, 50),
            rtt_p95_ms: ms(&self.rtt_us, 95),
            rtt_max_ms: ms(&self.rtt_us, 100),
            guest_max_gap_ms: ms(&self.gaps_us, 100),
            guest_gaps_over_250_ms: self.gaps_us.iter().filter(|&&v| v > 250_000).count(),
        }
    }
}

impl Phase {
    pub fn print(&self) {
        println!(
            "  {} frames | {} direct, {} relay, {} unknown",
            self.frames, self.direct, self.relayed, self.unknown
        );
        println!(
            "  Round trip median {:.1} ms | p95 {:.1} ms | worst {:.1} ms",
            self.rtt_p50_ms, self.rtt_p95_ms, self.rtt_max_ms
        );
        println!(
            "  Longest gap at guest {:.1} ms | {} gaps over 250 ms",
            self.guest_max_gap_ms, self.guest_gaps_over_250_ms
        );
    }
}

#[test]
fn nearest_rank_preserves_slow_tail() {
    assert_eq!(percentile(&[4, 2, 180, 10, 5], 95), Some(180));
    assert_eq!(percentile(&[4, 2, 180, 10, 5], 50), Some(5));
    assert_eq!(percentile(&[], 95), None);
}
