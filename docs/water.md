The current approach to rendering water, and it's limitations:

## We have seas, lakes, and rivers, which look different in real life.

Solution: Split the difference.
* Small lapping waves with a small amount of foam at shorelines.
* Show river currents

## As light rays penetrate water, illumination falls off.
* Ruled out: volumetric rendering, too expensive.
* Ruled out: making the water surface opaque, this changes the look in ways I don't like.
Solution: tint the ground based on height

What we lose:
* lakes at different altitudes

## Mirror surface

Problem: To look like water, reflection should vary by angle
* The formula is well known, and we can use a cheap noise sky
* Ruled out: Screen-space reflections. Too expensive, and because we are mostly looking down at 45 degrees, doesn't buy is that much. The main loss is characters standing on the shoreline or in the shallows
* Choppy water isn't as mirror-like, so we can compensate by making the water surface rough.

What we give up: The water looks most reflective when the camera is angled so that the reflection of the sun disk is on screen; other angles looks like a sheet of plastic.

## Waves

Original solution was simplex noise using a permuatation polynomial. This was later changed to sampling a noise texture, and summing several samples with different transforms.

What we lose:
* Even with bi-linear filtering and summing up to 8 samples, the digital character of the water is apparent.

Large scale waves are done in the vertex shader where it's cheap; small scale waves done in fragment, and affect normals, not positions.

## Water currents and moving water

Continuously animating the sample position (the usual approach to moving water) causes stretching and compression where the moving water interfaces with still.

Solution: a sum of water moving in different directions, where the weight is biased based on the aggregate current. Summing all the directions equally yields still water. I've tried this and it doesn't look terrible.

## Water as Obstacles

For game purposes, we want the water to be impassable. However:
* In real life, water is not an absolute barrier, people avoid water because:
  * They don't want to get wet
  * They don't want to catch cold
  * They don't want to be swept downstream
* In the prequel, water was deadly, but not a wall:
  * If the character went into deep water, they would sink and drown (can't swim)
  * Characters animated splashing with particles (sprites, not 3d)
  * They could save themselves by moving back to the shore quickly enough
    * This requires impassable rivers to be at least 2 meters deep
    * If slope is more than 45 degrees, character is trapped and can't climb to shore
    * This puts a minimum width of 4-5 meters on impassible rivers
