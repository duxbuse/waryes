"""The running order, score clocks and mix settings of No Sun Tomorrow."""
from collections.abc import Callable
from dataclasses import dataclass

import abbey
import ashfall
import city
import convoy
import names
import procession
import scorch
import tomorrow
import vigil
import wake
from percussion import Battery


@dataclass(frozen=True)
class Track:
    title: str
    arrange: Callable[[Callable, Battery], None]
    beats: int
    bpm: int
    hall: float
    # Peak levels of the three percussion groups before the hall and master.
    drums: float = .32
    snare: float = .108
    metal: float = .095

    @property
    def seconds(self):
        return self.beats * 60 / self.bpm + 4

    def filename(self, number):
        return f"{number:02}-{self.title.lower().replace(' ', '-')}"


SCORES = {
    1: Track('Cold Abbey', abbey.arrange, 160, 72, 1.08),
    2: Track('Iron Procession', procession.arrange, 180, 82, .28, drums=.345, snare=.205),
    3: Track('Scorched Earth', scorch.arrange, 352, 156, .48),
    4: Track('Blackwater Vigil', vigil.arrange, 144, 64, .51),
    5: Track('No Sun Tomorrow', tomorrow.arrange, 320, 148, .43),
    6: Track('The Hollow City', city.arrange, 224, 101, .38),
    7: Track('The Last Convoy', convoy.arrange, 270, 124, .36, drums=.325, snare=.093),
    8: Track('Red Wake', wake.arrange, 336, 156, .43, drums=.52),
    9: Track('Ashfall', ashfall.arrange, 144, 66, .56),
    10: Track('Names in Stone', names.arrange, 144, 66, .89),
}
