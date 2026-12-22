//! What the fill form needs from its host that Slint cannot do itself.

use slint::{ComponentHandle as _, Model as _};

/// Enter in a field moves to the next field that is switched on, and submits when there is none
/// (Slint cannot search the field list). Enter again on an emptied suggestion submits too.
pub fn wire_enter(window: &crate::TemplateFillWindow) {
    let weak = window.as_weak();
    window.on_accepted(move |at| {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let fields = window.get_fields();
        // Only an emptied suggestion is empty, not required and flagged: Enter there means "send it so".
        let marked = usize::try_from(at)
            .ok()
            .and_then(|at| fields.row_data(at))
            .is_some_and(|f| !f.required && !f.error.is_empty() && f.value.trim().is_empty());
        if marked {
            window.invoke_submit();
            return;
        }
        let next = (usize::try_from(at).map_or(0, |at| at + 1)..fields.row_count())
            .find(|&n| fields.row_data(n).is_some_and(|f| f.enabled))
            .and_then(|n| i32::try_from(n).ok());
        match next {
            Some(n) => window.invoke_focus_field(n),
            None => window.invoke_submit(),
        }
    });
}
