use crate::app::theme::Theme;
use iu_ui::blue_theme::SimpleBlueTheme;
use michiu::{prelude::*, ui::a11y};

pub mod button;
pub mod button_group;
pub mod icon;
pub mod text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::Display, strum::EnumIter)]
#[allow(clippy::enum_variant_names)]
pub enum ComponentList {
    Button,
    ButtonGroup,
    Input,
    List,
    Modal,
    Popover,
    Tab,
    Toggle,
    Icon,
    Text,
}

pub(crate) fn create_component_entity(c_list: ComponentList, is_dark: bool) -> Entity {
    let theme = if is_dark {
        SimpleBlueTheme::dark()
    } else {
        SimpleBlueTheme::light()
    };
    match c_list {
        ComponentList::Button => button::container(&theme),
        ComponentList::ButtonGroup => button_group::container(&theme),
        ComponentList::Icon => icon::container(&theme),
        ComponentList::Text => text::container(&theme),
        ComponentList::Input => wrapper([section("SimpleInput", [text("SimpleInput")])]),
        ComponentList::List => wrapper([section("SimpleList", [text("SimpleList")])]),
        ComponentList::Modal => wrapper([section("SimpleModal", [text("SimpleModal")])]),
        ComponentList::Popover => wrapper([section("SimplePopover", [text("SimplePopover")])]),
        ComponentList::Tab => wrapper([section("SimpleTab", [text("SimpleTab")])]),
        ComponentList::Toggle => wrapper([section("SimpleToggle", [text("SimpleToggle")])]),
    }
}

pub(crate) fn wrapper<I>(e: I) -> Entity
where
    I: IntoIterator<Item = Entity>,
{
    v_flex(ii().gap(40.0).p(20.0).r(3.0).size_max()).children(e)
}

pub(crate) fn section<I>(s: &'static str, e: I) -> Entity
where
    I: IntoIterator<Item = Entity>,
{
    v_flex(ii().gap(20.0)).children([
        section_header(s),
        h_flex(
            ii().justify_center()
                .items_start()
                .gap(30.0)
                .r(3.0)
                .p(40.0)
                .border_solid(1.0)
                .border_color(dynamic(|t: &Theme| t.border)),
        )
        .children(e),
    ])
}

fn section_header(s: &'static str) -> Entity {
    text(s)
        .tag::<a11y::AHeading2>()
        .modify(ii().text_color(dynamic(|t: &Theme| t.text)).font_size(18.0))
}
