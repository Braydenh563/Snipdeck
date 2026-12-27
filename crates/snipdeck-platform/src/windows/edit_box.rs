//! The text box of Windows 11's Notepad, asked by message ([`crate::edit_box`]).
//!
//! Every message used is below `WM_USER`, so Windows carries its text and pointers into the other
//! process. They are sent with a time limit: an app that hangs must not hang Snipdeck.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Controls::{
    EM_GETLINE, EM_GETSEL, EM_LINEFROMCHAR, EM_LINEINDEX, EM_REPLACESEL, EM_SCROLLCARET, EM_SETSEL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GetClassNameW, GetGUIThreadInfo, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SendMessageTimeoutW,
};

use crate::edit_box::{EditBox, Replaced, TextMark, replace_before_caret};

/// The class of the box in Windows 11's Notepad. The older Notepad's `Edit` loses no keys.
const NOTEPAD_BOX: &str = "RichEditD2DPT";

/// How long all the looks for the code may take together: Snipdeck's windows wait meanwhile.
const LOOK: Duration = Duration::from_secs(1);

/// How long the box may take to select the code and to say that it did.
const SELECT: Duration = Duration::from_secs(1);

/// How long it may take to put the text in.
const REPLACE: Duration = Duration::from_secs(5);

/// Replaces the text of `mark` before the caret by `text`, when Windows 11's Notepad has the focus.
pub(super) fn replace(mark: TextMark, text: &str) -> Replaced {
    let Some(mut focused) = focused_box() else {
        return Replaced::No;
    };
    replace_before_caret(&mut focused, mark, text, &mut || {
        std::thread::sleep(crate::pipeline::POLL_INTERVAL);
    })
}

/// The box with the focus in the window in front.
fn focused_box() -> Option<NotepadBox> {
    let mut info = GUITHREADINFO {
        cbSize: u32::try_from(size_of::<GUITHREADINFO>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `info` is initialised with its size, as the call requires, and outlives the call.
    // Thread 0 is the one of the window in front.
    unsafe { GetGUIThreadInfo(0, &raw mut info) }.ok()?;
    if info.hwndFocus.is_invalid() {
        return None;
    }
    let mut name = [0u16; 64];
    // SAFETY: writes at most the slice's length into the slice; a stale window makes it fail.
    let length = unsafe { GetClassNameW(info.hwndFocus, &mut name) };
    let name = name.get(..usize::try_from(length).ok()?)?;
    (String::from_utf16_lossy(name) == NOTEPAD_BOX).then(|| NotepadBox::new(info.hwndFocus))
}

struct NotepadBox {
    window: HWND,
    /// Questions asked later than this have no answer.
    until: Instant,
}

impl NotepadBox {
    fn new(window: HWND) -> Self {
        Self {
            window,
            until: Instant::now() + LOOK,
        }
    }

    /// What is left of the time for questions.
    fn left(&self) -> Duration {
        self.until.saturating_duration_since(Instant::now())
    }

    /// Sends `message`; `None` when it was not answered within `limit`.
    ///
    /// # Safety
    ///
    /// `lparam` must be what `message` asks for, and stay valid for the call.
    unsafe fn ask(
        &self,
        message: u32,
        wparam: usize,
        lparam: isize,
        limit: Duration,
    ) -> Option<usize> {
        // No time limit would mean the shortest one Windows has.
        if limit.is_zero() {
            return None;
        }
        let mut answer = 0usize;
        // SAFETY: the caller vouches for `lparam`; `answer` outlives the call.
        let sent = unsafe {
            SendMessageTimeoutW(
                self.window,
                message,
                WPARAM(wparam),
                LPARAM(lparam),
                // Nothing else runs on this thread meanwhile: the controller is in use.
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                u32::try_from(limit.as_millis()).unwrap_or(u32::MAX),
                Some(&raw mut answer),
            )
        };
        (sent != LRESULT(0)).then_some(answer)
    }
}

impl EditBox for NotepadBox {
    fn selection(&mut self) -> Option<(usize, usize)> {
        let (mut start, mut end) = (0u32, 0u32);
        // SAFETY: the message writes one `u32` to each pointer; both outlive the call. (The
        // answer itself only has 16 bits for each.)
        unsafe {
            self.ask(
                EM_GETSEL,
                (&raw mut start) as usize,
                (&raw mut end) as isize,
                self.left(),
            )
        }?;
        Some((usize::try_from(start).ok()?, usize::try_from(end).ok()?))
    }

    fn line_of(&mut self, position: usize) -> Option<usize> {
        // SAFETY: the message takes no pointer.
        unsafe { self.ask(EM_LINEFROMCHAR, position, 0, self.left()) }
    }

    fn line_start(&mut self, line: usize) -> Option<usize> {
        // SAFETY: the message takes no pointer.
        let start = unsafe { self.ask(EM_LINEINDEX, line, 0, self.left()) }?;
        // The answer is an `i32`, -1 for a line that is not there: too large for a position.
        i32::try_from(start).ok()?;
        Some(start)
    }

    fn line(&mut self, line: usize, count: usize) -> Option<Vec<u16>> {
        // The first unit says how much room there is, which has to fit in it. (A caret further
        // into one line than that gets keys.)
        let room = u16::try_from(count.max(1)).ok()?;
        let mut units = vec![0u16; usize::from(room)];
        units[0] = room;
        // SAFETY: the buffer has the room its first unit says and outlives the call.
        let copied =
            unsafe { self.ask(EM_GETLINE, line, units.as_mut_ptr() as isize, self.left()) }?;
        units.truncate(copied.min(count));
        Some(units)
    }

    fn select(&mut self, from: usize, to: usize) -> bool {
        let Ok(to) = isize::try_from(to) else {
            return false;
        };
        self.until = Instant::now() + SELECT;
        // SAFETY: the message takes no pointer.
        unsafe { self.ask(EM_SETSEL, from, to, self.left()) }.is_some()
    }

    fn replace_selection(&mut self, text: &str) -> bool {
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        // SAFETY: `text` ends with a zero, as the message asks, and outlives the call. The 1 lets
        // the user undo it.
        let done = unsafe { self.ask(EM_REPLACESEL, 1, text.as_ptr() as isize, REPLACE) }.is_some();
        // SAFETY: the message takes no pointer.
        unsafe { self.ask(EM_SCROLLCARET, 0, 0, SELECT) };
        done
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::LoadLibraryW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, ES_AUTOVSCROLL, ES_MULTILINE, WINDOW_EX_STYLE,
        WINDOW_STYLE, WS_POPUP,
    };
    use windows::core::w;

    use super::*;

    /// Windows' own rich edit control, which Notepad's is built on, without a visible window.
    struct RichEdit(HWND);

    impl RichEdit {
        fn new(text: &str, width: i32) -> Self {
            // SAFETY: loads a system library by its name; it stays loaded.
            let _: HMODULE = unsafe { LoadLibraryW(w!("Msftedit.dll")) }.expect("rich edit");
            let style = WS_POPUP | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL).cast_unsigned());
            // SAFETY: the class was registered by the library; no pointer but the literals.
            let window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("RICHEDIT50W"),
                    w!(""),
                    style,
                    0,
                    0,
                    width,
                    200,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .expect("a rich edit window");
            let edit = Self(window);
            assert!(edit.asked().replace_selection(text));
            edit
        }

        fn asked(&self) -> NotepadBox {
            NotepadBox::new(self.0)
        }

        /// All of its text, line by line.
        fn read(&self) -> String {
            let mut asked = self.asked();
            let (_, end) = asked.selection().expect("the caret");
            let mut units = Vec::new();
            for line in 0..=asked.line_of(end).expect("the last line") {
                units.extend(asked.line(line, 1000).expect("a line"));
            }
            // The control may count the mark that ends every text.
            let text = String::from_utf16(&units).expect("text");
            text.trim_end_matches('\r').to_owned()
        }
    }

    impl Drop for RichEdit {
        fn drop(&mut self) {
            // SAFETY: the window was made by this thread and is destroyed once.
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }

    fn replace_in(edit: &RichEdit, mark: Option<TextMark>, text: &str) -> Replaced {
        replace_before_caret(&mut edit.asked(), mark.expect("a mark"), text, &mut || {})
    }

    #[test]
    fn a_rich_edit_control_replaces_the_code() {
        let edit = RichEdit::new("first\r\nword ;rc", 500);
        assert_eq!(
            replace_in(&edit, TextMark::of(";rc"), "Text"),
            Replaced::Yes
        );
        assert_eq!(edit.read(), "first\rword Text");
        assert_eq!(edit.asked().selection(), Some((15, 15)));
    }

    #[test]
    fn a_rich_edit_control_finds_text_over_lines_it_wraps() {
        // 60 pixels hold a word or two, so the text also breaks where the window ends.
        let text = "one two three four\r\nfive \u{1F600} six seve";
        let edit = RichEdit::new(&format!("before {text}"), 60);
        assert!(
            edit.asked().line_of(40).is_some_and(|line| line > 2),
            "it wraps"
        );
        let mark = TextMark::after_backspace("one two three four\r\nfive \u{1F600} six seven");
        assert_eq!(replace_in(&edit, mark, ";rc"), Replaced::Yes);
        assert_eq!(edit.read(), "before ;rc");
    }

    #[test]
    fn a_rich_edit_control_without_the_code_is_left_alone() {
        let edit = RichEdit::new("word ;rx", 500);
        assert_eq!(replace_in(&edit, TextMark::of(";rc"), "Text"), Replaced::No);
        assert_eq!(edit.read(), "word ;rx");
    }

    #[test]
    fn a_question_after_the_time_is_up_has_no_answer() {
        let edit = RichEdit::new("word ;rc", 500);
        let mut late = edit.asked();
        late.until = Instant::now();
        assert_eq!(late.selection(), None);
    }
}
