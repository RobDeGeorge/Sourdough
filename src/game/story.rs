//! The words of "Last Light".

use super::rules::{End, Run, PAGES};

pub const TITLE: &str = "LAST LIGHT";

pub const HOW: &str = "The keeper of this lighthouse is gone. You are the relief, for five nights.

*By day* find flasks of oil and bring them to the lighthouse door.
*By night* climb the tower and light the great lamp, or ships strike the rocks.
Lose three ships and you lose the post.

The wolf comes out from the second night on. He keeps away from the camp fire
and from the tower. Your lamp slows him; three blows drive him off.

*W A S D* move   *Shift* run   *Space* jump   *E* use   *F* lamp   *Mouse* strike   *Esc* menu";

pub const DUSK: [&str; 5] = [
    "Dusk. Climb the tower and light the great lamp",
    "Fog is coming in, and something howls on the hill",
    "The wind is up. It will find its way into the lantern room",
    "Fog again, and the wolf no longer waits for you to be alone",
    "The last night. Every ship on the coast is running from this storm",
];

const PAGES_WORDS: [&str; PAGES as usize] = [
    "3 October. Oil from the wreck of the Aurelie is still coming in, a flask at a time. The owners write that nobody else will be sent before spring. I have stopped asking them about the wolf.",
    "19 October. He does not come near the fire, nor through any door. Tonight he sat below the tower until morning, and looked not at me but at the light. I do not think he is hungry.",
    "2 November. I let the lamp go out for one hour, to see. He howled the whole hour, down at the rocks, where the Aurelie struck. At the first ship that came he ran up and down the shore as a dog does.",
    "11 November. It is in the old logbook. Every keeper here has written of a wolf, and none of them of the keeper before. I counted the names. I counted the winters. I have begun to wake with sand on my hands.",
    "30 November. If you read this, you are the relief. Keep it burning until the boat comes, and then go, and do not look back at the hill. Somebody has to watch the rocks when there is no light. I find I do not mind it.",
];

pub fn page(number: u8) -> (String, &'static str) {
    let i = (number.clamp(1, PAGES) - 1) as usize;
    (format!("A page of the keeper's logbook, {number} of {PAGES}"), PAGES_WORDS[i])
}

pub fn end(end: End, run: &Run) -> (&'static str, &'static str) {
    match end {
        End::Dismissed => ("The light has failed", "Three ships on the rocks. In the morning a boat comes with a letter from the owners, and no relief. From the hill something watches you row away."),
        End::Relieved if run.pages == PAGES => (
            "The keeper before you",
            "The relief is a young man with a new lamp. You tell him about the oil, the stair, the gusts. On the hill the wolf sits in the open, in daylight, and you raise a hand. After a while he goes down to the rocks, to his watch. You do not tell the young man that part. You leave him the logbook.",
        ),
        End::Relieved => ("Relieved", "Five nights, and the light is still burning. As the boat pulls out you see the wolf on the shore, looking after you. You never did find out what he wanted. Some pages of the logbook are still out there."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_has_words_and_stars_come_in_pairs() {
        for n in 1..=PAGES {
            assert!(page(n).1.len() > 80);
        }
        assert_eq!(HOW.matches('*').count() % 2, 0);
    }
}
