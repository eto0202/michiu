pub mod header;
pub mod main_area;
pub mod sidebar;
pub mod theme;

use crate::{app::theme::Theme, component_list::ComponentList};
use iu_ui::{MichiuTheme, SimpleBlueTheme};
use michiu::prelude::*;

pub fn create_root() -> Entity {
    let theme = create_r_signal(Theme::dark());
    let user_theme = SimpleBlueTheme::dark().read();
    let comp_type = create_r_signal(ComponentList::Button);
    let search_text = create_r_signal(SearchText(String::new()));
    let sort_order = create_r_signal(SidebarSortOrder::Ascending);

    v_flex(move || {
        ii().size_full()
            .bg_color(theme.get().background)
            .backdrop_acrylic()
    })
    .provide(theme)
    .provide(user_theme)
    .provide(comp_type)
    .provide(search_text)
    .provide(sort_order)
    .children([
        header::header(),
        h_flex(ii().grow().size_full().overflow_hidden())
            .children([sidebar::sidebar(), main_area::main_area()]),
    ])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchText(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarSortOrder {
    Ascending,
    Descending,
}
