//! The speech card, which remarks and conversations show a line in: the speaker's name and the
//! line on a dark band fading at its ends, ruled above and below. A new line waits for the shown one
//! to fade out and a short pause, then fades in.
//!
//! Each part fades by its own alpha, as Bevy draws no subtree as one picture below a root (X161);
//! where parts overlap, the caps over the rules' curls, the one below shows through mid-fade. The
//! text's shadow fades at the cube of the text's alpha, so it is all but gone while the text is
//! translucent, which would otherwise show it through the glyphs.

use bevy::{
    prelude::*,
    scene::{bsn, Scene},
    sprite::{BorderRect, TextureSlicer},
    text::FontSourceTemplate,
    ui::widget::NodeImageMode,
};
use panoply_core::GAME_UI_FONT;

/// One rule's half, from its curl to its tip: `cap-side.png`, 250 by 25 pixels, drawn at half
/// size. Mirrored, the halves' curls meet at the rule's centre.
const RULE_HALF: &str = "modals/speech/cap-side.png";
const RULE_HEIGHT: f32 = 12.5;
/// The curl and the tip, in the art's pixels, which keep their shape while the line between them
/// stretches.
const RULE_SLICES: BorderRect = BorderRect {
    min_inset: Vec2::new(24., 0.),
    max_inset: Vec2::new(12., 0.),
};
/// The cap at each rule's centre, over the curls: `cap-middle.png`, 34 by 24 pixels.
const RULE_CAP: &str = "modals/speech/cap-middle.png";
const RULE_CAP_SIZE: Vec2 = Vec2::new(17., 12.);
/// How far the rules reach past the band's sides, and stand off its top and bottom, and the
/// caps likewise, in logical pixels, as faery placed them.
const RULE_OVERHANG: f32 = 5.;
/// Between a rule's halves, so the curls stand apart under the cap.
const RULE_GAP: f32 = 4.;
const RULE_TOP: f32 = -14.;
const RULE_BOTTOM: f32 = -13.;
const CAP_TOP: f32 = -17.;
const CAP_BOTTOM: f32 = -16.;

/// The band's padding about the text.
const CARD_PADDING: Vec2 = Vec2::new(32., 8.);

/// The band: dark green, more so toward its ends, which fade out.
const BAND_MIDDLE: Color = Color::srgba(0., 0.196, 0.082, 0.8);
const BAND_EDGE: Color = Color::srgba(0., 0.11, 0.063, 0.8);

const TEXT_SIZE: f32 = 20.;
const SPEAKER_COLOR: Color = Color::srgb(0.6, 0.6, 0.733);
const LINE_COLOR: Color = Color::srgb(0.867, 0.867, 0.867);
const SHADOW_COLOR: Color = Color::srgba(0., 0., 0., 0.75);
const SHADOW_OFFSET: Vec2 = Vec2::new(0., 2.);

/// How long a line takes to fade in, or out, in seconds.
const FADE_SECS: f32 = 0.2;
/// How long the card stays empty between one line and the next, in seconds, so they read as
/// spoken apart.
const PAUSE_SECS: f32 = 0.25;

/// A line spoken, as a card shows it.
#[derive(Clone, PartialEq, Debug, Default, Reflect)]
pub struct SpokenLine {
    /// The speaker's name, or empty for none.
    pub speaker: String,
    pub text: String,
}

/// A speech card's root. Set `line` to show a line, or `None` to fade the card out.
#[derive(Component, Default, Clone, Reflect)]
#[reflect(Component, Default)]
pub struct SpeechCard {
    pub line: Option<SpokenLine>,
    /// The line the card shows, which lags `line` while the old one fades out.
    shown: Option<SpokenLine>,
    /// The shown line's alpha, from 0 to 1.
    alpha: f32,
    /// How long the card has stood empty between two lines.
    paused: f32,
}

impl SpeechCard {
    /// Whether the card shows its line in full, or is empty without one: no fade or pause under
    /// way.
    pub fn is_settled(&self) -> bool {
        self.shown == self.line && (self.line.is_none() || self.alpha >= 1.)
    }
}

/// A part of a speech card that fades with it.
#[derive(Component, Default, Clone, Copy, PartialEq, Reflect)]
#[reflect(Component, Default)]
enum CardPart {
    /// The dark band behind the text: the card's root.
    #[default]
    Band,
    /// A rule's half or its cap.
    Art,
    /// The speaker's name, the text's root, which carries the shadow.
    Speaker,
    /// The line, a span after the name.
    Line,
}

pub(crate) struct SpeechPlugin;

impl Plugin for SpeechPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<SpeechCard>()
            .register_type::<CardPart>()
            .add_systems(Update, fade_cards);
    }
}

/// A speech card, hidden until given a line. The pointer passes through it.
pub fn speech_card() -> impl Scene {
    bsn! {
        Node {
            padding: UiRect::axes(px(CARD_PADDING.x), px(CARD_PADDING.y)),
            // Room for the rules and caps outside the band.
            margin: UiRect::vertical(px(-CAP_TOP.min(RULE_TOP))),
        }
        SpeechCard
        CardPart::Band
        BackgroundGradient({band(0.)})
        Pickable::IGNORE
        Visibility::Hidden
        Children [
            @rule(px(RULE_TOP), Val::Auto, false)
            --
            @rule(Val::Auto, px(RULE_BOTTOM), true)
            --
            @cap(px(CAP_TOP), Val::Auto, false)
            --
            @cap(Val::Auto, px(CAP_BOTTOM), true)
            --
            Text("")
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(TEXT_SIZE),
            }
            TextColor({SPEAKER_COLOR.with_alpha(0.)})
            TextLayout { justify: Justify::Center }
            TextShadow { offset: SHADOW_OFFSET, color: {SHADOW_COLOR.with_alpha(0.)} }
            CardPart::Speaker
            Pickable::IGNORE
            Children [
                TextSpan("")
                TextFont {
                    font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                    font_size: FontSize::Px(TEXT_SIZE),
                }
                TextColor({LINE_COLOR.with_alpha(0.)})
                CardPart::Line
            ]
        ]
    }
}

/// A rule along the band's top or bottom: two halves, each mirrored so the curls meet at the
/// centre, stretched between curl and tip.
fn rule(top: Val, bottom: Val, flip_y: bool) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(-RULE_OVERHANG),
            right: px(-RULE_OVERHANG),
            top: top,
            bottom: bottom,
            height: px(RULE_HEIGHT),
            column_gap: px(RULE_GAP),
        }
        Pickable::IGNORE
        Children [
            @rule_half(true, flip_y)
            --
            @rule_half(false, flip_y)
        ]
    }
}

/// A rule's half. Bevy mirrors a flipped image's texture but not its slices, so a mirrored half
/// swaps its insets itself, or its curl would land in the tip's slice.
fn rule_half(flip_x: bool, flip_y: bool) -> impl Scene {
    let border = match flip_x {
        true => BorderRect {
            min_inset: RULE_SLICES.max_inset,
            max_inset: RULE_SLICES.min_inset,
        },
        false => RULE_SLICES,
    };
    bsn! {
        Node { flex_grow: 1., flex_basis: px(0) }
        ImageNode {
            image: RULE_HALF,
            color: {Color::WHITE.with_alpha(0.)},
            flip_x: flip_x,
            flip_y: flip_y,
            image_mode: {NodeImageMode::Sliced(TextureSlicer {
                border,
                ..default()
            })},
        }
        CardPart::Art
        Pickable::IGNORE
    }
}

/// The cap at a rule's centre.
fn cap(top: Val, bottom: Val, flip_y: bool) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: top,
            bottom: bottom,
            justify_content: JustifyContent::Center,
        }
        Pickable::IGNORE
        Children [
            Node { width: px(RULE_CAP_SIZE.x), height: px(RULE_CAP_SIZE.y) }
            ImageNode {
                image: RULE_CAP,
                color: {Color::WHITE.with_alpha(0.)},
                flip_y: flip_y,
            }
            CardPart::Art
            Pickable::IGNORE
        ]
    }
}

/// The band's gradient at `alpha`.
fn band(alpha: f32) -> Vec<Gradient> {
    let fade = |color: Color| color.with_alpha(color.alpha() * alpha);
    vec![LinearGradient::to_right(vec![
        ColorStop::percent(BAND_EDGE.with_alpha(0.), 0.),
        ColorStop::percent(fade(BAND_EDGE), 4.),
        ColorStop::auto(fade(BAND_MIDDLE)),
        ColorStop::percent(fade(BAND_EDGE), 96.),
        ColorStop::percent(BAND_EDGE.with_alpha(0.), 100.),
    ])
    .into()]
}

/// Fades each card's line out when its line changes, pauses, then fades the new one in; a card
/// without a line hides.
fn fade_cards(
    time: Res<Time<Real>>,
    mut cards: Query<(Entity, &mut SpeechCard, &mut Visibility)>,
    children: Query<&Children>,
    mut parts: Query<(
        &CardPart,
        Option<&mut BackgroundGradient>,
        Option<&mut ImageNode>,
        Option<&mut Text>,
        Option<&mut TextSpan>,
        Option<&mut TextColor>,
        Option<&mut TextShadow>,
    )>,
) {
    let step = time.delta_secs() / FADE_SECS;
    for (entity, mut card, mut visibility) in &mut cards {
        let mut swap = false;
        let alpha = if card.shown != card.line {
            if card.shown.is_some() && card.alpha > 0. {
                card.paused = 0.;
                (card.alpha - step).max(0.)
            } else if card.shown.is_some() && card.line.is_some() && card.paused < PAUSE_SECS {
                card.paused += time.delta_secs();
                continue;
            } else {
                card.paused = 0.;
                swap = true;
                0.
            }
        } else if card.shown.is_some() {
            (card.alpha + step).min(1.)
        } else {
            0.
        };
        if !swap && alpha == card.alpha {
            continue;
        }
        let card = &mut *card;
        card.alpha = alpha;
        if swap {
            card.shown = card.line.clone();
            visibility.set_if_neq(match card.shown {
                Some(_) => Visibility::Inherited,
                None => Visibility::Hidden,
            });
        }
        let shown = card.shown.as_ref();
        for part in std::iter::once(entity).chain(children.iter_descendants(entity)) {
            let Ok((part, gradient, image, text, span, color, shadow)) = parts.get_mut(part) else {
                continue;
            };
            match part {
                CardPart::Band => {
                    if let Some(mut gradient) = gradient {
                        gradient.0 = band(alpha);
                    }
                }
                CardPart::Art => {
                    if let Some(mut image) = image {
                        image.color = Color::WHITE.with_alpha(alpha);
                    }
                }
                CardPart::Speaker => {
                    if let (true, Some(mut text)) = (swap, text) {
                        text.0 = match shown {
                            Some(line) if !line.speaker.is_empty() => {
                                format!("{}: ", line.speaker)
                            }
                            _ => String::new(),
                        };
                    }
                    if let Some(mut color) = color {
                        color.0 = SPEAKER_COLOR.with_alpha(alpha);
                    }
                    if let Some(mut shadow) = shadow {
                        shadow.color =
                            SHADOW_COLOR.with_alpha(SHADOW_COLOR.alpha() * alpha.powi(3));
                    }
                }
                CardPart::Line => {
                    if let (true, Some(mut span)) = (swap, span) {
                        span.0 = shown.map_or_else(String::new, |line| line.text.clone());
                    }
                    if let Some(mut color) = color {
                        color.0 = LINE_COLOR.with_alpha(alpha);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(SpeechPlugin).init_resource::<Time<Real>>();
        app
    }

    fn line(text: &str) -> Option<SpokenLine> {
        Some(SpokenLine {
            speaker: "Guardsman".into(),
            text: text.into(),
        })
    }

    /// Advances the clock by `secs`, then updates.
    fn tick(app: &mut App, secs: f32) {
        let mut time = app.world_mut().resource_mut::<Time<Real>>();
        time.update_with_duration(Duration::from_secs_f32(secs));
        app.update();
    }

    fn card(app: &App, card: Entity) -> &SpeechCard {
        app.world().get::<SpeechCard>(card).unwrap()
    }

    #[test]
    fn a_new_line_waits_for_the_old_to_fade_out() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .update_with_duration(Duration::ZERO);
        let entity = app
            .world_mut()
            .spawn((SpeechCard::default(), Visibility::Hidden))
            .id();
        app.world_mut().get_mut::<SpeechCard>(entity).unwrap().line = line("Halt.");
        tick(&mut app, 0.);
        assert_eq!(card(&app, entity).shown, line("Halt."));
        assert_eq!(
            app.world().get::<Visibility>(entity),
            Some(&Visibility::Inherited)
        );
        assert!(!card(&app, entity).is_settled());
        tick(&mut app, FADE_SECS);
        assert_eq!(card(&app, entity).alpha, 1.);
        assert!(card(&app, entity).is_settled());

        app.world_mut().get_mut::<SpeechCard>(entity).unwrap().line = line("Move along.");
        tick(&mut app, FADE_SECS / 2.);
        assert_eq!(card(&app, entity).shown, line("Halt."));
        tick(&mut app, FADE_SECS);
        assert_eq!(card(&app, entity).alpha, 0.);
        // Faded out, the card pauses empty before the next line.
        tick(&mut app, PAUSE_SECS / 2.);
        assert_eq!(card(&app, entity).shown, line("Halt."));
        tick(&mut app, PAUSE_SECS);
        tick(&mut app, 0.);
        assert_eq!(card(&app, entity).shown, line("Move along."));
        assert_eq!(card(&app, entity).alpha, 0.);

        app.world_mut().get_mut::<SpeechCard>(entity).unwrap().line = None;
        tick(&mut app, 0.);
        assert_eq!(card(&app, entity).shown, None);
        assert_eq!(
            app.world().get::<Visibility>(entity),
            Some(&Visibility::Hidden)
        );
    }
}
