//! The palette list's half of the [`Controller`]: using a colour from the swatch strip, the
//! palette menu (Copy all as …, Export …) and the file a palette is saved as. The text and the
//! files come from `snipdeck_colour`; this wires them to the clipboard and the Save dialog.

use snipdeck_colour::{
    PaletteColour, PaletteCopy, PaletteFile, Scheme, palette_file, palette_text,
};
use snipdeck_core::UseMode;
use snipdeck_platform::{
    file_dialog::SaveKind,
    payload::{Data, Payload},
    pipeline::{Clipboard, Keyboard, Timing},
};

use super::symbol_ctl::{IconSave, SaveOutcome};
use super::{Controller, Effect, Library, PaletteSwatchView, PanelMenu, ViewerView, failed};
use crate::{
    host::ClipboardText,
    toast::{self, Toast, ToastKind, ToastMessage},
    usecase::UseError,
};

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// The shown palette's colours with their titles, in list order (empty when the shown list is not
    /// a palette).
    pub(super) fn palette_colours(&self) -> Vec<PaletteColour> {
        self.model
            .palette_items()
            .into_iter()
            .map(|p| PaletteColour {
                title: p.title,
                colour: p.colour,
            })
            .collect()
    }

    /// The strip's squares: each colour with the tip resting on it says (title and hex).
    pub(super) fn palette_swatches(&self) -> Vec<PaletteSwatchView> {
        self.model
            .palette_items()
            .into_iter()
            .map(|p| PaletteSwatchView {
                colour: [p.colour.r, p.colour.g, p.colour.b, p.colour.a],
                tip: snipdeck_colour::swatch_tip(&p.title, p.colour),
            })
            .collect()
    }

    /// A click on swatch `index` of the strip: the colour's item is pasted into the Target (as a
    /// click on a pinned chip does, whatever the Panel's click setting), or copied when `copy`
    /// (Shift held).
    pub fn use_palette_swatch(&mut self, index: usize, copy: bool) -> Vec<Effect> {
        let Some(item) = self.model.palette_items().into_iter().nth(index) else {
            return Vec::new();
        };
        let mode = if copy { UseMode::Copy } else { UseMode::Paste };
        let used = self.use_item(item.id, mode);
        self.after_use(&used)
    }

    /// A right click on the strip: opens the palette menu on its own (no item menu under it).
    pub fn open_palette_menu(&mut self) {
        if self.model.palette_items().is_empty() {
            return;
        }
        self.menu_targets.clear();
        self.menu_parent = None;
        self.menu = PanelMenu::Palette;
    }

    /// Row `index` of the palette menu: "Copy all as …" (the first rows) or "Export …". The menu
    /// closes.
    pub(super) fn choose_palette(&mut self, index: usize) -> Vec<Effect> {
        self.menu = PanelMenu::None;
        self.menu_targets.clear();
        self.menu_parent = None;
        if let Some(how) = PaletteCopy::ALL.get(index).copied() {
            self.copy_palette(how);
            return Vec::new();
        }
        let files = PaletteCopy::ALL.len();
        if let Some(file) = index
            .checked_sub(files)
            .and_then(|n| PaletteFile::ALL.get(n))
        {
            return vec![Effect::SavePalette(*file)];
        }
        match index - files - PaletteFile::ALL.len() {
            0 => self.open_palette_grid(),
            1 => self.menu = PanelMenu::PaletteShades,
            _ => {}
        }
        Vec::new()
    }

    /// "Contrast grid": the palette's colours on each other, in the Panel's viewer.
    pub fn open_palette_grid(&mut self) {
        if self.model.palette_items().is_empty() {
            return;
        }
        self.panel_grid = true;
    }

    /// The viewer's contrast grid; `None` when it is not open or the palette is gone.
    pub(super) fn palette_grid_view(&self) -> Option<ViewerView> {
        let colours = self.palette_colours();
        let first = self.model.palette_items().into_iter().next()?;
        let title = self
            .model
            .list()
            .map_or_else(String::new, |l| l.name.as_str().to_owned());
        Some(ViewerView {
            item: first.id,
            title,
            text: String::new(),
            text_cut: false,
            code: true,
            masked: false,
            image: None,
            grid: Some(snipdeck_colour::contrast_grid(&colours)),
        })
    }

    /// A row of the "Shades of a colour…" list: that colour becomes the Colours tab's colour,
    /// which shows its tints and shades, and the Panel goes there.
    pub(super) fn choose_palette_shades(&mut self, index: usize) -> Vec<Effect> {
        self.menu = PanelMenu::None;
        let Some(item) = self.model.palette_items().into_iter().nth(index) else {
            return Vec::new();
        };
        self.set_colour(item.colour);
        self.set_colour_scheme(Scheme::TintsShades);
        vec![Effect::ShowPanel, Effect::ShowColours]
    }

    /// "Copy all as …": the shown palette written as `how`, on the clipboard. False when the
    /// palette is empty or the clipboard failed (a toast says so).
    pub fn copy_palette(&mut self, how: PaletteCopy) -> bool {
        let colours = self.palette_colours();
        if colours.is_empty() {
            return false;
        }
        let Some(payload) = Payload::new(vec![Data::Text(palette_text(&colours, how))]) else {
            return false;
        };
        if let Err(error) = self.services.clipboard.write_persistent(&payload) {
            self.show_toast(toast::after_error(&UseError::Platform(error)));
            return false;
        }
        self.note_activity();
        self.show_toast(Toast {
            kind: ToastKind::Success,
            message: ToastMessage::PaletteCopied {
                count: colours.len(),
                how,
            },
        });
        true
    }

    /// First half of "Export …": renders `file` and finds the dialog (the host asks it with no
    /// borrow held, then calls `finish_icon_save`, as for an icon).
    ///
    /// # Errors
    ///
    /// `SaveOutcome::Unavailable` when the machine has no file dialog; `SaveOutcome::Failed` (with
    /// a toast) when the palette is empty or the file cannot be made.
    pub fn prepare_palette_save(&mut self, file: PaletteFile) -> Result<IconSave, SaveOutcome> {
        let Some(picker) = self.file_picker() else {
            return Err(SaveOutcome::Unavailable);
        };
        let name = self
            .model
            .list()
            .map_or_else(String::new, |l| l.name.as_str().to_owned());
        let Some(bytes) = palette_file(file, &name, &self.palette_colours()) else {
            self.show_toast(failed());
            return Err(SaveOutcome::Failed);
        };
        let kind = match file {
            PaletteFile::Png => SaveKind::Png,
            PaletteFile::Gpl => SaveKind::Gpl,
            PaletteFile::Txt => SaveKind::Txt,
        };
        let suggested = snipdeck_colour::file_stem(&name);
        Ok(IconSave::for_file(kind, &suggested, bytes, picker))
    }
}
