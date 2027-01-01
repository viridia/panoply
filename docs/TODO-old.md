# TODO

Future:

- Floor surface texture rotation

# Bevy Issues

- [Support archive assets](https://github.com/bevyengine/bevy/issues/12279)

# Project hierarchy

- actors
  - ApplySkill
  - SceneryInteraction

# Convert PNG to premultiplied alpha:

```
convert quest.png -background black -alpha Remove quest.png -compose Copy_Opacity -composite quest.png
convert artwork/export/editor/building.png -background black -alpha Remove artwork/export/editor/building.png -compose Copy_Opacity -composite assets/editor/building.png
```
