//! The lesson uses the desktop grid's actual pixel geometry. Its recognizer
//! has no path into native input, model requests or the command queue.
use super::*;

pub const REVIEW: &str = "Check the request, then say approve or no.";
pub const MANUAL: &str = "Check the request. Use your talk key to say approve or no.";
pub const CHOOSE: &str = "Choose the app you want to open.";
pub const CLOSE: &str = "Close the focused app? Say approve or no.";
pub const RETRY: &str = "Could you say that again?";
pub const APP_NAME: &str = "Please say the full app name.";
pub const LINES: [&str; 14] = [
    "Let's try it together. Say, show grid.",
    "The star is in the middle. Say, zoom five.",
    "Now say click two.",
    "That's where the click lands. With the grid open, say move two to point without clicking.",
    "Hi, I'm Canopy. What can I help you with?",
    "You're welcome.",
    "Say show grid. To get closer, say zoom and a number. Then say click and the number you want.",
    "In your browser, try saying open a new tab. Or say show grid to point anywhere on your screen.",
    REVIEW, MANUAL, CHOOSE, CLOSE, RETRY, APP_NAME,
];

fn matches_step(step: u8, text: &str) -> bool {
    let Some(action) = commands::route(text) else {
        return false;
    };
    match step {
        0 => action["action"] == "show grid",
        1 => action["action"] == "zoom" && action["cell"] == 5,
        2 => action["action"] == "click" && action["cell"] == 2,
        _ => false,
    }
}
impl Desk {
    pub(super) fn lesson_step(&mut self, step: u8) {
        self.end_voice();
        self.notice.clear();
        self.tutorial = Some(step);
        self.grid = match step {
            1 => Some(self.screen),
            2 | 3 => Some(self.screen.cell(5)),
            _ => None,
        };
        self.listen_at = later(250);
        if self.prefs["read_aloud"] != false && !self.smoke {
            self.speaking = true;
            self.audio.submit(audio::Job::Say(
                LINES[step as usize].into(),
                false,
                self.prefs["natural_voice"] != false,
            ));
        }
    }
    pub(super) fn leave_lesson(&mut self) {
        self.end_voice();
        self.tutorial = None;
        self.grid = None;
        self.lesson_voice = false;
        self.notice.clear();
        if self.prefs["guided_setup"] == true {
            self.page = Page::Settings;
        }
    }
    pub(super) fn lesson_tick(&mut self) {
        if self.lesson_voice
            && self.tutorial.is_some_and(|step| step < 3)
            && self.mic == Mic::Off
            && !self.speaking
            && Instant::now() >= self.listen_at
            && !self.smoke
        {
            self.mic = Mic::Opening;
            self.audio.submit(audio::Job::Listen {
                hold: false,
                pointer: true,
                apps: Arc::default(),
            });
        }
    }
    pub(super) fn lesson_event(&mut self, event: audio::Event) {
        let Some(step) = self.tutorial else { return };
        match event {
            audio::Event::Started => {
                self.notice.clear();
                self.mic = Mic::Hearing;
            }
            audio::Event::Preview(text) => self.preview = text,
            audio::Event::Heard(text, _, _) => {
                self.preview.clear();
                self.mic = Mic::Off;
                self.listen_at = later(100);
                if matches!(text.as_str(), "stop" | "cancel" | "stop listening") {
                    self.leave_lesson();
                } else if matches_step(step, &text) {
                    self.lesson_step(step + 1);
                } else if !text.is_empty() {
                    self.notice = "Try again or use the button.".into();
                }
            }
            audio::Event::Spoke => {
                self.speaking = false;
                self.listen_at = later(240);
            }
            audio::Event::Error(_) => {
                if self.speaking {
                    self.speaking = false;
                } else {
                    self.end_voice();
                    self.lesson_voice = false;
                    self.notice = "Mic unavailable. Use the buttons.".into();
                }
            }
            _ => (),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn practice_accepts_only_the_current_instruction() {
        for (step, phrase) in ["show grid", "zoom five", "click two"].iter().enumerate() {
            assert!(matches_step(step as u8, phrase));
            for other in [
                "click",
                "approve",
                "open new tab",
                "click nine",
                "assist type hello",
                "zoom two",
                "type stop",
            ] {
                assert!(!matches_step(step as u8, other));
            }
        }
    }
}
