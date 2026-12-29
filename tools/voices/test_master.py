import unittest
import numpy as np
from master import pitch, prepare


class RecordingTests(unittest.TestCase):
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
