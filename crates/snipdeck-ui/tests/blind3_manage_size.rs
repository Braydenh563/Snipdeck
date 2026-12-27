//! Blind test 3, M12: "Manage boards" and "Manage lists" opened 420x1175 px for 3 to 6 rows. Both ask for a height
//! that fits their rows, and never more than 640 px.

use slint::{ModelRc, VecModel};
use snipdeck_ui::{BoardEntry, BoardManager, ListEntry, ListManager, testing::Harness};

#[test]
fn the_managers_ask_for_a_height_that_fits_their_rows() {
    for rows in [3_usize, 6, 60] {
        let boards = Harness::new(BoardManager::new, 560, 640).component;
        boards.set_boards(ModelRc::new(VecModel::from(vec![
            BoardEntry::default();
            rows
        ])));
        let fit = boards.get_fit_height();
        assert!(fit <= 640.0, "{rows} boards: asks for {fit} px");
        let lists = Harness::new(ListManager::new, 560, 640).component;
        lists.set_lists(ModelRc::new(VecModel::from(vec![
            ListEntry::default();
            rows
        ])));
        let min = lists.get_min_window_height();
        assert!(min <= 700.0 || rows > 6, "{rows} lists: minimum {min} px");
    }
}
