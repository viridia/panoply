# Widget styles

Panoply, an RPG built on Bevy, draws its game UI's widgets from artwork: nine-patched frames and
tinted text. Their behaviour comes from Bevy's headless widgets (`bevy_ui_widgets`). This doc is
about their look: a style sheet per kind of widget, shared by every instance, in place of the pair
of systems each widget otherwise writes to follow its states. It is designed to serve other games as
well, so nothing in it names a Panoply type. Nothing here is implemented yet.

## Requirements

1. A widget's look follows its states: hovered, pressed, focused, checked, selected, expanded,
   disabled, and states a widget library or game declares, such as a slider's dragging.
2. A sheet is made once and shared. An instance holds a handle to it and its current states, never a
   copy of its rules.
3. A sheet sets any of Bevy's visual components: `ImageNode` with a `TextureSlicer`,
   `BackgroundColor`, `BorderColor`, `BorderRadius`, `BoxShadow`, gradients, `TextColor`, and
   `UiTransform`, which moves, scales and turns a node after layout, and `MaterialNode`. It can also
   set `Visibility`, as for a checkbox's mark, and `EntityCursor`. It never sets layout (`Node`), so
   a change of state never moves the widgets around it.
4. A change of state can transition over time.
5. No cascade. What styles an entity is named at the widget, and a check lists the rules that never
   take effect.
6. Sheets are assets, which a mod can replace.
7. A sheet file can say anything a sheet in Rust can, so an artist can author one in an editor. Only
   declaring a state, and a look that follows a value, take code.

A look that follows a value, not a state, stays in the widget's code: a slider's thumb is placed by
a `Changed<SliderValue>` system of its own. Placing it is layout, hard to express in an asset and
easy in code.

## Model

- **Sheet**: an asset holding an ordered list of rules and the sheet's transitions.
- **Rule**: a condition, the parts it styles, and a patch: a scene of components, with no children.
  A rule that names no parts styles the root.
- **State**: a type deriving `StyleState`, which a file names by the `name` it declares. The seven
  built-ins live in a module, `state::Hovered`, `state::Pressed`, `state::Disabled`,
  `state::Checked`, `state::Selected`, `state::Expanded` and `state::Focused`, so their names never
  collide with `bevy_ui`'s components.
- **Condition**: an expression tree over states (see Conditions).
- **Variant**: a different sheet, not a state. A primary button and a plain one have a sheet each,
  and so does a checkbox that activates on press, which never shows its pressed look. In Rust a
  variant is the base sheet's function called with other values; faery's five button colours are one
  function called five ways.
- **Part**: an entity in the widget's own template marked `StylePart("label")`, with one name per
  entity. A rule for a part reads the states of the widget's root. Parts never reach into another
  widget, even a child one.
- **Root**: the entity holding `WidgetStyle`, found by that component and never by name.
- **Instance**: `WidgetStyle(Handle<StyleSheet>)` on the widget's root, and its current states: one
  bit per state its sheet reads.

A part's name is not its `Name`. A `Name` is for debugging and for finding an entity in its scene,
and a caller can override the root's. Parts that look alike are listed together in the sheet's rule,
not given a shared name. An entity that needs two looks is split into a part and a child part. Two
widgets whose parts share names can share a sheet, as a checkbox and a radio button do.

A single name falls short when a sub-scene is used twice, as a number input's two arrows might be:
the scene would name the part "arrow" and each use add "increment" or "decrement", but a `StylePart`
set by the outer scene replaces the inner one. If a widget needs that, a marker component becomes a
second way to name a part, since BSN lets an entity hold several: in Rust by its type,
`part::<Decrement>()`, and in a file by its short name (`TypeRegistry::get_with_short_type_path`). A
short name two registered types share is a load error naming both.

Order is the only precedence. A pressed button is also hovered, so its pressed rule comes after its
hovered one; disabled comes last, so it wins over both. `Not` is the other way out: a hovered rule
that reads `(state::Hovered, Not(state::Disabled))` holds whatever its place.

## States

A state is declared like a `bevy_action_map` context: a type, and how its verdict is reached.

```rust
#[derive(StyleState, Reflect)]
#[style_state(name = "dragging")]
pub struct Dragging;

// A field of one component: the `Changed<SliderDragState>` filter is supplied.
app.add_style_state_from::<Dragging, SliderDragState>(|drag| drag.dragging);

// A system of any parameters, writing a verdict per widget.
app.add_style_state::<Cooling>(
    |abilities: Query<(Entity, &Cooldown)>, time: Res<Time>, mut states: StyleStates<Cooling>| {
        for (entity, cooldown) in &abilities {
            states.set(entity, cooldown.ends > time.elapsed());
        }
    },
);

// A global state: a run condition, as a context's. Its verdict reaches every widget that reads it.
app.add_style_state::<GamepadActive>(resource_equals(LastInput::Gamepad));
```

A widget library declares its own states, so `Dragging` belongs with `bevy_ui_widgets`' slider, not
in each game. The plugin declares the seven built-ins the same way, by observers on `bevy_ui`'s
markers (`Pressed`, `InteractionDisabled`, `Checked`, `Selected`, `Expanded`) and on changes of
`Hovered`, which holds a bool. `state::Focused` is visible focus: the root is `InputFocus`'s entity
and `InputFocusVisible` is set, the first per widget and the second global.

A state whose component Bevy keeps only on entities that already hold it names that component, as
`#[style_state(name = "hovered", requires = Hovered)]`: picking updates `Hovered` and
`DirectlyHovered` only where they exist, so a widget without one would never look hovered. When a
root gets a sheet that reads the state, the component is inserted if missing (`insert_if_new`),
through `Commands` from the observer on `WidgetStyle`'s insertion, or when the sheet resolves for a
widget that held it before then. `add_style_state_from::<S, C>` requires `C` itself. The built-ins
take the same path; of them, only `state::Hovered` requires anything.

Every verdict goes through the writer, which compares it with the widget's bit, so a flip is exact
and a verdict that hasn't changed costs a comparison. When to look is the declaring author's: a
state is evaluated again only as often as its system's filter allows, the contract `Changed` has
everywhere in Bevy. A system with no filter is correct and runs every frame; a filter that misses an
input leaves the state stale. `Cooling` reads `Time`, so it has none.

## Conditions

A condition is an expression tree over states, held once in the sheet and evaluated only while it
resolves. It takes query filters' words, though not their machinery, which is static types and can't
come from an asset:

| Rust | File | Holds when |
|---|---|---|
| `ALWAYS` | a rule with no `When` | always |
| `state::Hovered` | `When(Is("hovered"))` | hovered |
| `(state::Hovered, state::Pressed)` | `When(All([Is("hovered"), Is("pressed")]))` | all of them |
| `Not(state::Disabled)` | `When(Not(Is("disabled")))` | not disabled |
| `Or((state::Hovered, Dragging))` | `When(Any([Is("hovered"), Is("dragging")]))` | any of them |
| `(Or((state::Hovered, state::Focused)), Not(state::Disabled))` | `When(All([Any([Is("hovered"), Is("focused")]), Not(Is("disabled"))]))` | nested |

A rule takes `impl Into<StyleCondition>`. In a file, a rule's `When` component holds the same tree
as reflected data, `StyleCondition`, naming each state by its declared `name`. Its lists need list
values in BSN files (see Sheets in files). Resolution and the dead-rule check ask a condition two
things: the states it reads, its leaves, and whether it holds for one combination of them.

## Layers

A widget drawn in layers has a part per layer. Faery's dialog button
([DialogControls.css.ts](../../faery/packages/game-ui/src/components/DialogControls.css.ts)) had
five, each placed over the button:

1. A background colour, brighter when hovered or visibly focused.
2. An ornamental frame.
3. A glow: a 2 px border with a radial gradient, blurred.
4. A sharper 1 px border of the same kind.
5. A focus ring, ignoring picking, shown with focus.

In Panoply each is a child in the button's template, which places it; the sheet styles each by its
`StylePart`. Faery's glows were stacked blurred borders, the way CSS designers stack shadows for an
eased fall-off. In Panoply a glow is a sliced image with alpha, drawn in white and tinted by
`ImageNode::color`: the art holds the fall-off, and the sheet sets the tint per state and variant,
which transitions. It can sit inside the edge or outside it. `BoxShadow`, which holds a list of
shadows each with its own blur, also stacks an outer glow, but has no inset shadow. `bevy_ui` has no
saturation filter: a disabled look is a tint or its own art.

An animated layer, such as a slowly moving pattern behind a frame, is a `MaterialNode` whose shader
reads the time. A material's parameters live in its asset, shared by every node that uses it, so a
look that changes by state is a material asset per combination, and a change of state swaps the
handle. A handle can't transition; a cross-fade is two layers whose alphas do.

## Resolution

When a sheet is added, it resolves every combination of the states its conditions read into a table,
indexed by a widget's bits. A row holds a scene per part: the rules whose conditions hold, in order,
resolved into one `ResolvedScene`. Rules resolved into the same scene patch a component field by
field, so a hovered rule that sets only `image` keeps the `image_mode` of the rule before it. Most
combinations match the same set of rules, so the rows are kept once per set, and the table holds an
index into them. A button reading three states has 8 rows and a few distinct scenes.

Resolving consumes a scene, and a rule takes part in many rows, so a rule in Rust holds a function
that makes its patch, called once per row.

When a widget's states change, its row's scenes are applied to its root and parts: one lookup, with
no condition evaluated per widget. Applying takes the world (`ResolvedSceneRoot::apply` takes an
`EntityWorldMut`), so a system that runs in parallel with others finds the widgets whose row changed
and queues a command for each, which applies at the next flush. Every command uses one
`BundleScratch`, whose arena keeps its size between uses, so after the first few changes applying
allocates nothing. Each entity gets one insert of every component its scene names, however many
rules made the scene, and so at most one archetype move.

Applying replaces each component the scene names whole and leaves the others, so the layering
happens at resolution, never on the entity. A component whose value didn't change between rows is
written all the same: its hooks and observers run, and `Changed` sees it. A path in a patch becomes
a handle each time it is applied, a lookup in the asset server; a sheet in Rust can name handles
instead. Two load errors follow from replacing whole:

- A component a rule sets must also be set by a rule that always holds, coming before it. Otherwise
  leaving the hovered state would leave the hovered colour behind.
- A rule's patch has no children. Applying it would spawn them, on every change of state.

A patch's templates should only make components. One with side effects (`@bundle_template`) runs at
every apply of every row the rule is in, and the sheet can't see it to check. A thing that should
happen once as a state begins, such as a sound on hover, is an observer, not a rule.

A component the sheet sets belongs to the sheet: the widget's template leaves it out.

`StylePreview(bits)` on a root holds its states at fixed bits, overriding the writers, so an editor
shows each look without hovering or pressing, and a test takes a screenshot of one.

## Transitions

The sheet names the fields that transition, each with a duration and an easing. A field is a
component and an accessor, with get and set, typed by its value. A value transitions if it
implements `bevy_math`'s `TryStableInterpolate`, as `Color`, `Val`, `f32`, the vectors, `Rot2` and
`Vec<T>` of any of them do. An image or atlas index switches at once, so an `ImageNode` transitions
by its `color` field while its image switches. `ShadowStyle`, `BorderColor`, `BorderRadius` and
`Val2` lack the trait, and the orphan rule keeps it from being added outside Bevy, so until Bevy
implements it for them, an accessor reaches their fields: `BorderColor`'s `top`, a `Color`.

A transition holds its start, its target, the time since it began and its duration. A change of
state starts a new one from the current value, even mid-way, to the new combination's value: a sheet
has many combinations, not two ends to run between. When the new target is the previous start, as
when hover ends part-way through its fade, the duration is scaled by how far the transition had got,
as in CSS.

An easing is a `bevy_curve` `EaseFunction`, which is reflected, so a file names it as a Rust sheet
does: `EaseFunction::CubicOut`, `Steps(4, JumpAt::End)`. A transition samples it at the fraction of
its duration gone and interpolates by the result. The default is `Linear`. `Back` and `Elastic`
overshoot, sampling outside 0 to 1, so the value passes its target and returns; a colour can pass
its gamut while it does. A reversed transition keeps its easing, so an easing that starts slowly
starts slowly again from the value where it turned.

The sheet knows when it resolves which fields transition, so it builds their type-erased steps once.
A widget holds a transition component only while a field is moving, and loses it when the last one
finishes. The driver runs in `PostUpdate`, before `UiSystems::Prepare`.

A value that fails to interpolate jumps to its target, as one that never transitions does. The sheet
sees every row's values, so it tries each transitioning field between every pair of rows when it
resolves, and logs a warning naming the field and the rows that will jump. The trait fails in two
ways:

- A `Val` changes its unit between rows (`MismatchedUnitsError`): `Px` can't interpolate to
  `Percent`.
- A list changes its length (`VecInterpolateError::MismatchedLength`), as a `BoxShadow` would once
  `ShadowStyle` has the trait. A state that adds a shadow, to fade it in, gives the resting rule a
  transparent one in its place.

Picking hits a node where its transform puts it, so a root that grows on hover can lose the hover
at its new edge, shrink back, and flicker. Grow a part that ignores picking instead.

## Dead rules

A component in a rule is dead when no row's final value comes from it: a later rule that holds
wherever it does sets the same component. The check walks the table the sheet already built, and
sees whole components, since a resolved template is opaque. A sheet with a dead rule logs a warning
naming the rule and the component, each time it resolves.

## Diagnostics

The load errors, dead rules and fields that will jump are values, not only lines in the log: each
names the sheet, the rule, the part and the component or field. The log prints them, and an editor
marks the rule. A rule is named by its index: a sheet in Rust has no file, and where a rule is in
its file waits on Bevy's loader keeping source spans, which BSN's syntax tree doesn't today.

## Sheets in Rust

A sheet built in code is a function returning a `StyleSheet`, added under a handle a template names:

```rust
const DIALOG_BUTTON: Handle<StyleSheet> = uuid_handle!("…");

app.add_style_sheet(DIALOG_BUTTON, || dialog_button_sheet(DULLGREEN));

fn dialog_button_sheet(colors: ButtonColors) -> StyleSheet {
    StyleSheet::default()
        .rule(ALWAYS, ROOT, move || bsn! { BackgroundColor(colors.fill) })
        .rule(Or((state::Hovered, state::Focused)), ROOT, move || bsn! {
            BackgroundColor(colors.hover)
        })
        .rule(ALWAYS, ["border"], || bsn! {
            ImageNode {
                image: "widgets/button-border.png",
                image_mode: NodeImageMode::Sliced(TextureSlicer { border: BorderRect::all(14.0) }),
            }
        })
        .rule(ALWAYS, ["ring"], || bsn! { Visibility::Hidden })
        .rule(state::Focused, ["ring"], || bsn! { Visibility::Inherited })
        .rule(ALWAYS, ["label"], || bsn! { TextColor(Color::WHITE) })
        .rule(state::Disabled, ["label"], || bsn! { TextColor(DISABLED_TEXT) })
}
```

The template names it as `WidgetStyle(DIALOG_BUTTON)`, and a sheet from a file the same way, by
path: `WidgetStyle("ui/button.style")`. A base sheet is a function another calls before adding its
own rules.

## Sheets in files

A sheet file is a BSN scene file, loaded by Bevy's own loader once BSN asset files land (X145), with
nothing of its own to parse. Its root lists the rules in a relationship of the sheet's own,
`StyleRules [ ... ]`, rather than `Children`. Each rule is an entity whose `When` and `Parts` are
reflected components and whose other components are its patch, so any tool that reads BSN, an editor
included, reads a sheet. The sheet is never spawned. The dialog button's sheet, in part:

```
StyleRules [
    BackgroundColor(Color::Srgba(Srgba {
        red: 0.133, green: 0.298, blue: 0.306, alpha: 1.0
    }))
    --
    When(Any([Is("hovered"), Is("focused")]))
    BackgroundColor(Color::Srgba(Srgba {
        red: 0.137, green: 0.380, blue: 0.392, alpha: 1.0
    }))
    --
    Parts(["ring"]) Visibility::Hidden
    --
    Parts(["ring"]) When(Is("focused")) Visibility::Inherited
]
```

A file resolves as a sheet in Rust does, each rule once per row, so it needs two things BSN files
don't have yet, which Panoply asks of Bevy while its loader is designed (X192):

- **A scene that resolves more than once.** `Scene::resolve` takes its scene, and a `ScenePatch`
  resolves once. A scene loaded from a file is reflected data, which could be cloned or resolve by
  reference; it is `bsn!`'s scenes, made of closures, that can't, and a Rust rule's function already
  wraps one of those. Everything else a row needs exists: scenes resolved in order into one
  `ResolvedScene` patch field by field, and applying is repeatable.
- **List values**, for `When`'s `All` and `Any` and for `Parts`. BSN's syntax tree has none today.

If Bevy declines the first, rules patch whole components instead: each rule resolves once, as a
`ScenePatch` does, and a row takes each component's template from the last rule that holds, cloned
(`ErasedTemplate::clone_template`). A rule then restates its whole component, so a hovered tint on
an `ImageNode` repeats its image and slicing. The same file means something else under each model,
so the choice is made before file sheets ship.

A sheet extends another as a scene does, by `:"ui/base.style"` at its root.

A file has no variables: a variant is a sheet of its own. Variables fit BSN's syntax poorly, and
their one customer, faery's five colours, is five sheets. See Opportunities. Variants as function
parameters are for programmers, in Rust.

An editor edits a sheet file's syntax tree, which keeps its comments and imports, and either saves
it as BSN or compiles it in memory. It never serializes spawned entities, and a sheet is never
spawned. An edit resolves the sheet again, as a changed file does (Loading), so the two are one
path. A file's syntax serves people writing it by hand; the editor needs none of its own.

## Loading

A sheet built in code is resolved when it is added. A sheet from a file:

- A template that names its sheet, as in `WidgetStyle("ui/button.style")`, isn't spawned until the
  sheet is loaded with its dependencies: the sheets it extends and the images its rules name.
- The sheet resolves into the asset itself, in a system on `LoadedWithDependencies` ordered before
  scenes spawn, as `resolve_scene_patches` does for scenes.
- A `WidgetStyle` inserted later, by code rather than a template, isn't waited for. The widget keeps
  its current look until the new sheet resolves.

An observer on the insertion of `WidgetStyle` applies the widget's row. A changed sheet file
resolves again, and every widget holding it has its row applied, so a look can be tuned while the
game runs.

## Feathers

Feathers, Bevy's editor widgets, could style its widgets with sheets too. Each of its controls
styles itself by hand, with a pair of systems, as does every widget in Bevy's
`examples/ui/widgets/standard_widgets.rs`:

- One runs on `Changed<Hovered>`, since `Hovered` is a component holding a bool, or on `Added<T>`
  for the markers: `Pressed`, `Checked`, `InteractionDisabled`, `Selected`, `Expanded`.
- The other reads a `RemovedComponents<T>` for each marker, since a removal can't be a query filter.
  It looks each entity up again and repeats the first system's work.

Both find the parts by searching the descendants for a marker component, and both call a function
that chooses each part's colour token through nested `if`s, one branch per combination of states.
Value components (`Changed<SliderValue>`, `Changed<ColorSwatchValue>`) and theme switches
(`Changed<ThemeContext>`) each have their own systems. The example's button, menu item, checkbox,
radio and slider take 374 lines of such systems; as sheets in Rust, about 60.

A sheet replaces the state handling: the state bits and their observers in place of the system
pairs, `StylePart` in place of the descendant search, and ordered rules in place of the branches.
`ActivateOnPress` and `ButtonVariant` become variants. Value components keep their systems.

Feathers' theming would need the theming opportunity below. Its `Theme*Color` components hold a
token, a string resolved through the current theme. The theme holds only colours, so a token can't
become anything else, but its name is unchecked: a missing one logs a warning and draws fuchsia, at
runtime, on the first frame that uses it.

It replaces little of feathers' size. Of its 13,000 lines, the number input, tabs and colour input
make up 6,000, and nearly all of it is behaviour and layout. The styling is a few hundred lines in
each simple control. A sheet would make the styling regular, not small.

## Opportunities

Not requirements: each is taken up if a good design turns up, and left otherwise.

- **Variables.** A sheet names a value instead of writing it, `$accent`, and a sheet extending it
  redefines it, typed by the field it fills and checked when the sheet loads. Its gate is a customer
  that a sheet per variant serves badly.
- **Theming.** Panoply has fixed variants and no themes. A palette, an asset of typed variables
  beneath every sheet's own, would let a theme swap one asset, and a theme switch resolve each sheet
  again. It needs variables first.
- **Surface levels.** Feathers resolves a token differently by the surface a widget sits on
  (`semantic_overrides`), with the level copied down the tree to every descendant
  (`Propagate<ThemeContext>`). The level could be a state, so a sheet resolves each level once and a
  widget moving between surfaces changes state.
- **Libraries.** Several sheets in one file as labeled sub-assets (`"ui/game.style#button"`), the
  root holding a handle to each, as glTF does. A base sheet sits beside its variants, and one handle
  preloads them all; a mod then replaces the whole file to change one sheet. Moving to libraries
  changes only the paths in templates.

## Open questions

- How a sheet file extends another: whether BSN's inheritance (`:"ui/base.style"`) appends the
  file's `StyleRules` to the base's or replaces them.
- Whether a file's paths can become handles once, when the sheet resolves, rather than at each
  apply.
