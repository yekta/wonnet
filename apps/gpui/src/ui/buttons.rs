//! Buttons. Every one hovers at once, can be disabled, can carry an icon and has a pending
//! state, with the spinner where the icon goes. Half of the button gap is padded inside each
//! hit area, so faces side by side show the gap while their hit areas touch.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Div, Hsla, MouseButton, SharedString, Stateful, Window, div, px};

use super::{MenuEntry, OnClick, Symbol, Tooltip, icon, icon_in, line, menu_under, open_menu, spinner};
use crate::theme::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Variant {
    /// Filled in the primary colour: the one thing a page is for.
    Primary,
    /// Filled in green: what finishes a thing done.
    Success,
    /// Newton's pill.
    #[default]
    Outline,
    /// Words alone.
    Ghost,
    /// A pill in red.
    Destructive,
}

/// What a control rests on, which picks what it hovers in so that the hover shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Surface {
    /// The page: the bars, the list, a sheet.
    #[default]
    Page,
    /// The card that fills the page: an open thread, a message being written.
    PageCard,
    /// A form's card: a settings group's.
    Card,
    /// A menu, an alert, the banner and the toast.
    Popover,
}

impl Surface {
    /// What a small control on it hovers in.
    pub fn hover(self) -> ThemeColor {
        match self {
            Self::Page => BACKGROUND_ACCENT,
            Self::PageCard => CARD_ACCENT_STRONGER,
            Self::Card => FORM_CARD_ACCENT,
            Self::Popover => POPOVER_ACCENT_STRONGER,
        }
    }
}

/// What a button that opens a menu offers, built when it is clicked.
pub type MenuBuilder = Rc<dyn Fn(&mut Window, &mut App) -> Vec<MenuEntry>>;

fn click_or_menu(
    id: &SharedString,
    pending: bool,
    disabled: bool,
    on_click: Option<OnClick>,
    menu: Option<MenuBuilder>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let id = id.clone();
    move |event, window, cx| {
        cx.stop_propagation();
        if pending || disabled {
            return;
        }
        if let Some(menu) = &menu {
            let entries = menu(window, cx);
            open_menu(id.clone(), entries, None, window, cx);
            return;
        }
        if let Some(on_click) = &on_click {
            on_click(event, window, cx);
        }
    }
}

/// A button with words: `primary`, `success`, `outline`, `ghost` or `destructive`.
#[derive(IntoElement)]
pub struct ActionButton {
    id: SharedString,
    title: SharedString,
    symbol: Option<Symbol>,
    variant: Variant,
    size: ControlSize,
    pending: bool,
    wide: bool,
    icon_only: bool,
    disabled: bool,
    chevron: bool,
    surface: Surface,
    tooltip: Option<SharedString>,
    on_click: Option<OnClick>,
    menu: Option<MenuBuilder>,
}

impl ActionButton {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            symbol: None,
            variant: Variant::Outline,
            size: ControlSize::Regular,
            pending: false,
            wide: false,
            icon_only: false,
            disabled: false,
            chevron: false,
            surface: Surface::Page,
            tooltip: None,
            on_click: None,
            menu: None,
        }
    }

    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A chevron after the words: the button opens a choice.
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }

    pub fn surface(mut self, surface: Surface) -> Self {
        self.surface = surface;
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub fn menu(mut self, builder: impl Fn(&mut Window, &mut App) -> Vec<MenuEntry> + 'static) -> Self {
        self.menu = Some(Rc::new(builder));
        self
    }
}

impl RenderOnce for ActionButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let height = self.size.height();
        let (foreground, hover_foreground) = match self.variant {
            Variant::Primary => (PRIMARY_FOREGROUND, PRIMARY_FOREGROUND),
            Variant::Success => (SUCCESS_FOREGROUND, SUCCESS_FOREGROUND),
            Variant::Outline => (PRIMARY, PRIMARY),
            Variant::Ghost => (MUTED_FOREGROUND, FOREGROUND),
            Variant::Destructive => (DESTRUCTIVE, DESTRUCTIVE),
        };
        let (fill, hover_fill): (Option<Hsla>, Hsla) = match self.variant {
            Variant::Primary => (Some(cx.color(PRIMARY)), cx.tint(PRIMARY, opacity::LIT)),
            Variant::Success => (Some(cx.color(SUCCESS)), cx.tint(SUCCESS, opacity::LIT)),
            Variant::Outline => (None, cx.tint(PRIMARY, opacity::COLOR_TINT)),
            Variant::Destructive => (None, cx.tint(DESTRUCTIVE, opacity::COLOR_TINT)),
            Variant::Ghost => (None, cx.color(self.surface.hover())),
        };
        let border = match self.variant {
            Variant::Outline => Some(cx.tint(PRIMARY, opacity::COLOR_BORDER)),
            Variant::Destructive => Some(cx.tint(DESTRUCTIVE, opacity::COLOR_BORDER)),
            _ => None,
        };
        let group = self.id.clone();
        let live = !self.disabled && !self.pending;
        let icon_side = self.size.icon() - 1.;
        let glyph = if self.pending {
            Some(spinner(icon_side, cx.color(foreground)).into_any_element())
        } else {
            self.symbol.map(|symbol| icon(symbol, icon_side).into_any_element())
        };
        let face = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(space::XS))
            .h(px(height))
            .rounded_full()
            .text_with(self.size.text(), cx.color(foreground))
            .when_some(fill, |face, fill| face.bg(fill))
            .when_some(border, |face, border| face.border_1().border_color(border))
            .when(live, |face| {
                face.group_hover(group.clone(), |face| face.bg(hover_fill).text_color(cx.color(hover_foreground)))
            })
            .when(self.icon_only, |face| face.w(px(height)))
            .when(!self.icon_only, |face| face.px(px(height / 2.)))
            .when(self.wide && !self.icon_only, |face| face.w_full())
            .when_some(glyph, |face, glyph| {
                face.child(div().when(!self.icon_only, |glyph| glyph.ml(px(-3.))).child(glyph))
            })
            .when(!self.icon_only, |face| face.child(div().whitespace_nowrap().child(self.title.clone())))
            .when(self.chevron, |face| face.child(div().mr(px(-3.)).child(icon(Symbol::ChevronDown, icon_side))));
        let tooltip = self.tooltip.clone().or_else(|| self.icon_only.then(|| self.title.clone()));
        let menu = menu_under(&self.id, cx);
        div()
            .id(self.id.clone())
            .group(group)
            .flex()
            .flex_none()
            .px(px(size::BUTTON_GAP / 2.))
            .when(self.wide, |hit| hit.w_full().flex_1())
            .when(self.disabled, |hit| hit.opacity(cx.number(opacity::DISABLED)))
            .when(live, |hit| hit.cursor_pointer())
            .when_some(tooltip, |hit, text| hit.tooltip(move |_, cx| Tooltip::view(text.clone(), cx)))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(click_or_menu(&self.id, self.pending, self.disabled, self.on_click, self.menu))
            .child(face)
            .children(menu)
    }
}

/// An icon in a thin circle, as Newton's toolbars drew them.
#[derive(IntoElement)]
pub struct IconButton {
    id: SharedString,
    symbol: Symbol,
    help: SharedString,
    size: ControlSize,
    active: bool,
    circled: bool,
    quiet: bool,
    strong: bool,
    pending: bool,
    floating: bool,
    disabled: bool,
    surface: Surface,
    on_click: Option<OnClick>,
    menu: Option<MenuBuilder>,
}

impl IconButton {
    pub fn new(id: impl Into<SharedString>, symbol: Symbol, help: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            symbol,
            help: help.into(),
            size: ControlSize::Regular,
            active: false,
            circled: true,
            quiet: false,
            strong: false,
            pending: false,
            floating: false,
            disabled: false,
            surface: Surface::Page,
            on_click: None,
            menu: None,
        }
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Lit in the primary colour: a reminder set, a filter on.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn plain(mut self) -> Self {
        self.circled = false;
        self
    }

    /// Fainter, for a control that should not call for attention.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// In the foreground's colour, for an icon on a bar.
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// Over content that scrolls under it, so filled with the background.
    pub fn floating(mut self) -> Self {
        self.floating = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// On the card that fills the page, whose hairlines are its own.
    pub fn on_card(self) -> Self {
        self.surface(Surface::PageCard)
    }

    pub fn on_popover(self) -> Self {
        self.surface(Surface::Popover)
    }

    pub fn surface(mut self, surface: Surface) -> Self {
        self.surface = surface;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub fn menu(mut self, builder: impl Fn(&mut Window, &mut App) -> Vec<MenuEntry> + 'static) -> Self {
        self.menu = Some(Rc::new(builder));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = self.size.height();
        let (tint, hover_tint) = if self.active {
            (PRIMARY, PRIMARY)
        } else if self.quiet {
            (MUTED_STRONGER_FOREGROUND, MUTED_FOREGROUND)
        } else if self.strong {
            (FOREGROUND, FOREGROUND)
        } else {
            (MUTED_FOREGROUND, FOREGROUND)
        };
        let hover_fill = self.surface.hover();
        let ring = if self.surface == Surface::PageCard { CARD_RULE } else { BORDER };
        let group = self.id.clone();
        let live = !self.disabled && !self.pending;
        let glyph = if self.pending {
            spinner(self.size.icon(), cx.color(tint)).into_any_element()
        } else {
            icon(self.symbol, self.size.icon()).into_any_element()
        };
        let menu = menu_under(&self.id, cx);
        let open = menu.is_some();
        let face = div()
            .size(px(side))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .text_color(cx.color(tint))
            .when(self.circled, |face| face.border_1().border_color(cx.color(ring)))
            .when(self.floating, |face| face.bg(cx.color(BACKGROUND)))
            .when(open, |face| face.bg(cx.color(hover_fill)).text_color(cx.color(hover_tint)))
            .when(live, |face| {
                face.group_hover(group.clone(), |face| face.bg(cx.color(hover_fill)).text_color(cx.color(hover_tint)))
            })
            .child(glyph);
        let help = self.help.clone();
        div()
            .id(self.id.clone())
            .group(group)
            .flex_none()
            .px(px(size::BUTTON_GAP / 2.))
            .when(self.disabled, |hit| hit.opacity(cx.number(opacity::DISABLED)))
            .when(live, |hit| hit.cursor_pointer())
            .tooltip(move |_, cx| Tooltip::view(help.clone(), cx))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(click_or_menu(&self.id, self.pending, self.disabled, self.on_click, self.menu))
            .child(face)
            .children(menu)
    }
}

/// A button that is only its content: a star, a sender's name, a word in a toast. `tint` is the
/// colour it hovers in, as a wash of it; `round` hovers in a circle, for a round face; `flush`
/// is clicked with room all round and is pulled out by it, so its content stands where it would
/// without it, and gives way to what is beside it; its wash hugs the words. Pressed is hovered.
#[derive(IntoElement)]
pub struct PlainButton {
    id: SharedString,
    help: Option<SharedString>,
    tint: Option<ThemeColor>,
    round: bool,
    flush: bool,
    surface: Surface,
    content: AnyElement,
    on_click: Option<OnClick>,
}

impl PlainButton {
    pub fn new(id: impl Into<SharedString>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            help: None,
            tint: None,
            round: false,
            flush: false,
            surface: Surface::Page,
            content: content.into_any_element(),
            on_click: None,
        }
    }

    pub fn round(mut self) -> Self {
        self.round = true;
        self
    }

    pub fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    pub fn surface(mut self, surface: Surface) -> Self {
        self.surface = surface;
        self
    }

    pub fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn tint(mut self, tint: ThemeColor) -> Self {
        self.tint = Some(tint);
        self
    }
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for PlainButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let fill = match self.tint {
            Some(tint) => cx.tint(tint, opacity::COLOR_TINT),
            None => cx.color(self.surface.hover()),
        };
        let on_click = self.on_click.clone();
        let group = SharedString::from(format!("plain-{}", self.id));
        let face = div().id(self.id.clone()).flex().items_center().min_h(px(size::SMALL)).cursor_pointer();
        // Flush, the wash hugs the words and the hit area keeps the room all round.
        let face = match self.flush {
            true => face.group(group.clone()).min_w_0().py(px(space::XS - space::XXS / 2.)).m(px(-space::XS)).child(
                div()
                    .id(SharedString::from(format!("{}-wash", self.id)))
                    .min_w_0()
                    .flex()
                    .items_center()
                    .px(px(space::XS))
                    .py(px(space::XXS / 2.))
                    .when(self.round, |wash| wash.rounded_full())
                    .when(!self.round, |wash| wash.rounded(px(radius::SM)))
                    .group_hover(group.clone(), move |wash| wash.bg(fill))
                    .group_active(group, move |wash| wash.bg(fill))
                    .child(self.content),
            ),
            false => face
                .justify_center()
                .px(px(space::XXS))
                .min_w(px(size::SMALL))
                .when(self.round, |face| face.rounded_full())
                .when(!self.round, |face| face.rounded(px(radius::SM)))
                .hover(move |face| face.bg(fill))
                .active(move |face| face.bg(fill))
                .child(self.content),
        };
        face.when_some(self.help.clone(), |face, help| face.tooltip(move |_, cx| Tooltip::view(help.clone(), cx)))
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                if let Some(on_click) = &on_click {
                    on_click(event, window, cx);
                }
            })
    }
}

/// A wide button on a card, for one of a few ways to do something: a mark, what it is, a line
/// about it and a chevron; the providers an account comes from.
pub fn option_button(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    detail: Option<SharedString>,
    mark: AnyElement,
    on_click: OnClick,
    cx: &App,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(space::M))
        .w_full()
        .min_h(px(size::OPTION))
        .px(px(space::L))
        .rounded(px(radius::MD))
        .bg(cx.color(CARD))
        .border_1()
        .border_color(cx.color(BORDER))
        .cursor_pointer()
        .hover(|button| button.bg(cx.color(FORM_CARD_ACCENT)))
        .on_click(move |event, window, cx| on_click(event, window, cx))
        .child(div().size(px(24.)).flex().items_center().justify_center().child(mark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(line(title, TextStyle::BodyStrong, cx))
                .when_some(detail, |words, detail| words.child(line(detail, TextStyle::Caption, cx))),
        )
        .child(icon(Symbol::ChevronRight, 14.).text_color(cx.color(MUTED_STRONGER_FOREGROUND)))
}

/// A key of a keybinding on a button that records another: its caps, or a plus to add one; while
/// it records, the keys pressed so far. A click elsewhere is told to `on_click_out`.
#[derive(IntoElement)]
pub struct KeyRecorder {
    id: SharedString,
    help: SharedString,
    caps: Option<Vec<String>>,
    recording: Option<SharedString>,
    surface: Surface,
    on_click: OnClick,
    on_click_out: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
}

impl KeyRecorder {
    pub fn new(
        id: impl Into<SharedString>,
        help: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            help: help.into(),
            caps: None,
            recording: None,
            surface: Surface::Page,
            on_click: Rc::new(on_click),
            on_click_out: None,
        }
    }

    pub fn caps(mut self, caps: Option<Vec<String>>) -> Self {
        self.caps = caps;
        self
    }

    /// The keys pressed so far, while it records.
    pub fn recording(mut self, recording: Option<SharedString>) -> Self {
        self.recording = recording;
        self
    }

    pub fn surface(mut self, surface: Surface) -> Self {
        self.surface = surface;
        self
    }

    pub fn on_click_out(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click_out = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for KeyRecorder {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = self.id.clone();
        let active = self.recording.is_some();
        let hover_fill = self.surface.hover();
        let face = match (self.recording, self.caps) {
            (Some(text), _) => div().text_in(TextStyle::Label, PRIMARY, cx).child(text).into_any_element(),
            (None, Some(caps)) => super::key_caps(caps, cx).into_any_element(),
            (None, None) => icon(Symbol::Plus, 13.).into_any_element(),
        };
        let help = self.help.clone();
        let on_click = self.on_click.clone();
        div()
            .id(self.id.clone())
            .group(group.clone())
            .flex_none()
            .px(px(size::BUTTON_GAP / 2.))
            .when(!active, |hit| hit.cursor_pointer())
            .tooltip(move |_, cx| Tooltip::view(help.clone(), cx))
            .on_click(move |event, window, cx| {
                if active {
                    return;
                }
                on_click(event, window, cx);
            })
            .when_some(self.on_click_out, |hit, out| hit.on_mouse_down_out(move |_, window, cx| out(window, cx)))
            .child(
                div()
                    .min_w(px(size::SMALL))
                    .min_h(px(size::SMALL))
                    .px(px(space::XXS))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(radius::SM))
                    .text_color(cx.color(MUTED_FOREGROUND))
                    .when(active, |face| face.bg(cx.color(BACKGROUND_ACCENT_STRONGER)))
                    .when(!active, |face| {
                        face.group_hover(group, |face| face.bg(cx.color(hover_fill)).text_color(cx.color(FOREGROUND)))
                    })
                    .child(face),
            )
    }
}

/// A thread's star: in the star colour when starred, and on hover over a wash of it.
#[derive(IntoElement)]
pub struct StarButton {
    id: SharedString,
    starred: bool,
    side: f32,
    on_click: OnClick,
}

impl StarButton {
    pub fn new(
        id: impl Into<SharedString>,
        starred: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { id: id.into(), starred, side: 20., on_click: Rc::new(on_click) }
    }
}

impl RenderOnce for StarButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = self.id.clone();
        let symbol = if self.starred { Symbol::StarFilled } else { Symbol::Star };
        let rest = if self.starred { STAR } else { MUTED_STRONGER_FOREGROUND };
        let on_click = self.on_click.clone();
        let glyph = div()
            .text_color(cx.color(rest))
            .group_hover(group.clone(), |glyph| glyph.text_color(cx.color(STAR)))
            .child(if symbol == Symbol::StarFilled {
                icon_in(symbol, self.side, cx.color(STAR))
            } else {
                icon(symbol, self.side)
            });
        div()
            .id(self.id.clone())
            .group(group)
            .flex()
            .items_center()
            .justify_center()
            .min_w(px(size::SMALL))
            .min_h(px(size::SMALL))
            .px(px(space::XXS))
            .rounded(px(radius::SM))
            .cursor_pointer()
            .hover(|face| face.bg(cx.tint(STAR, opacity::COLOR_TINT)))
            .tooltip(move |_, cx| Tooltip::view(if self.starred { "Unstar" } else { "Star" }, cx))
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                on_click(event, window, cx);
            })
            .child(glyph)
    }
}

/// An icon on a bordered circle of the page's colour over a page: back to the top of a list.
#[derive(IntoElement)]
pub struct FloatingButton {
    id: SharedString,
    symbol: Symbol,
    help: SharedString,
    small: bool,
    on_click: OnClick,
}

impl FloatingButton {
    pub fn new(
        id: impl Into<SharedString>,
        symbol: Symbol,
        help: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { id: id.into(), symbol, help: help.into(), small: false, on_click: Rc::new(on_click) }
    }

    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
}

impl RenderOnce for FloatingButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = if self.small { 40. } else { 56. };
        let on_click = self.on_click.clone();
        let help = self.help.clone();
        div()
            .id(self.id.clone())
            .size(px(side))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(cx.color(BACKGROUND))
            .border_1()
            .border_color(cx.color(BORDER))
            .shadow(cx.shadow(ShadowSize::Sm, opacity::SHADOW))
            .text_color(cx.color(FOREGROUND))
            .cursor_pointer()
            .hover(|face| face.bg(cx.color(BACKGROUND_ACCENT)))
            .tooltip(move |_, cx| Tooltip::view(help.clone(), cx))
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .child(icon(self.symbol, if self.small { ControlSize::Large.icon() } else { 22. }))
    }
}

/// The circle that selects threads: empty, or filled in the primary colour with a check.
#[derive(IntoElement)]
pub struct SelectCircle {
    id: SharedString,
    checked: bool,
    help: SharedString,
    on_click: OnClick,
}

impl SelectCircle {
    pub fn new(
        id: impl Into<SharedString>,
        checked: bool,
        help: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { id: id.into(), checked, help: help.into(), on_click: Rc::new(on_click) }
    }
}

impl RenderOnce for SelectCircle {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = self.id.clone();
        let help = self.help.clone();
        let on_click = self.on_click.clone();
        div()
            .id(self.id.clone())
            .group(group.clone())
            .flex_none()
            .px(px(size::BUTTON_GAP / 2.))
            .cursor_pointer()
            .tooltip(move |_, cx| Tooltip::view(help.clone(), cx))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .child(div().size(px(size::REGULAR)).flex().items_center().justify_center().child(select_circle(
                self.checked,
                Some(group),
                cx,
            )))
    }
}

/// The circle itself: filled with a check when selected, else a ring that darkens on hover.
pub fn select_circle(checked: bool, hover_group: Option<SharedString>, cx: &App) -> impl IntoElement + use<> {
    let side = size::SELECT_CIRCLE;
    let circle = div().size(px(side)).flex_none().rounded_full().flex().items_center().justify_center();
    if checked {
        return circle.bg(cx.color(PRIMARY)).child(icon_in(Symbol::Check, side * 0.67, cx.color(PRIMARY_FOREGROUND)));
    }
    circle.border(px(size::SELECT_LINE)).border_color(cx.color(BORDER)).when_some(hover_group, |circle, group| {
        circle.group_hover(group, |circle| circle.border_color(cx.color(MUTED_FOREGROUND)))
    })
}
