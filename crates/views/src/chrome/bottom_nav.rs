use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{App, Pixels, SharedString, Window, div, px, svg};
use router::{Destination, LibraryTab, Screen, navigate};
use ui::{ActiveTheme as _, Button, Label, Text};

/// How tall the bar stands, as a multiple of a row.
const HEIGHT: f32 = 1.6;
/// The pill behind the icon of the section that is open, and the icon in it.
const PILL_WIDTH: Pixels = px(64.);
const PILL_HEIGHT: Pixels = px(32.);
const GLYPH: Pixels = px(22.);
/// How strongly the pill takes the accent.
const PILL_TINT: f32 = 0.2;

/// The navigation along the foot of a phone-sized window: Search and the library, each an icon
/// over its name with a pill behind the open one.
#[derive(IntoElement)]
pub(crate) struct BottomNav {
    /// Whether it stands at the end of the mini player's row, on a phone on its side. It is
    /// only the icons there.
    pub(crate) beside: bool,
}

/// The tabs over a library page on a phone-sized window, which has no sidebar to switch from.
#[derive(IntoElement)]
pub(crate) struct LibraryTabs {
    current: LibraryTab,
}

impl BottomNav {
    pub(crate) fn height(window: &Window, cx: &App) -> Pixels {
        ui::snapped(cx.theme().metrics.row * HEIGHT, window)
    }
}

impl RenderOnce for BottomNav {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let beside = self.beside;
        let current = router::trail(cx).read(cx).current();
        let library = matches!(current, Destination::Library(_));
        let sections = [
            (
                "nav-search",
                "icons/search.svg",
                current == Destination::Search,
                Destination::Search,
            ),
            (
                "nav-library",
                "icons/library-big.svg",
                library,
                Destination::Library(LibraryTab::Songs),
            ),
        ];

        div()
            .id("bottom-nav")
            .role(Role::Navigation)
            .flex()
            .flex_none()
            .map(|this| match beside {
                true => this.h_full().pl(theme.metrics.pad),
                false => this.w_full().h(Self::height(window, cx)),
            })
            .children(sections.into_iter().map(|(key, icon, open, target)| {
                let ink = match open {
                    true => theme.foreground,
                    false => theme.muted_foreground,
                };
                div()
                    .id(SharedString::from(format!("bottom-{key}")))
                    .role(Role::Button)
                    .aria_label(i18n::lookup(key, None))
                    .flex()
                    .flex_col()
                    .map(|this| match beside {
                        true => this.flex_none().px(theme.metrics.pad),
                        false => this.flex_1().min_w_0(),
                    })
                    .items_center()
                    .justify_center()
                    .gap(theme.metrics.pad / 2.)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(PILL_WIDTH)
                            .h(PILL_HEIGHT)
                            .when(theme.radius > Pixels::ZERO, |pill| pill.rounded_full())
                            .when(open, |pill| pill.bg(theme.primary.opacity(PILL_TINT)))
                            .child(svg().path(icons::path(icon)).size(GLYPH).text_color(
                                match open {
                                    true => theme.primary,
                                    false => ink,
                                },
                            )),
                    )
                    .when(!beside, |this| {
                        this.child(
                            Label::new(i18n::lookup(key, None))
                                .text_size(theme.text(Text::Tiny))
                                .text_color(ink)
                                .truncate(),
                        )
                    })
                    // A second tap on the open section leaves it where it is.
                    .when(!open, |this| {
                        this.on_click(move |_, _, cx| navigate(target.clone(), cx))
                    })
            }))
    }
}

impl LibraryTabs {
    /// The tabs while a library page is open, or `None` on any other page.
    pub(crate) fn shown(cx: &App) -> Option<Self> {
        match router::trail(cx).read(cx).current() {
            Destination::Library(current) => Some(Self { current }),
            _ => None,
        }
    }
}

impl RenderOnce for LibraryTabs {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let screens = [
            Screen::Songs,
            Screen::Albums,
            Screen::Artists,
            Screen::Playlists,
        ];

        div()
            .id("library-tabs")
            .role(Role::TabList)
            .flex()
            .flex_none()
            .w_full()
            .gap(theme.metrics.pad)
            .px(theme.metrics.inset)
            .pt(theme.metrics.pad * 1.5)
            .pb(theme.metrics.pad / 2.)
            .overflow_x_scroll()
            .children(screens.into_iter().map(|screen| {
                let target = screen.destination();
                let open = target == Destination::Library(self.current);
                Button::new(SharedString::from(format!("library-tab-{}", screen.id())))
                    .label(i18n::lookup(screen.key(), None))
                    .flex_none()
                    .map(|tab| match open {
                        true => tab.primary(),
                        false => tab.outline(),
                    })
                    // Tabs stand in for one another, so Back leaves the library at once.
                    .on_click(move |_, _, cx| router::replace(target.clone(), cx))
            }))
    }
}
