# Music cover: show a wide picture whole instead of cropping it

## Why

The owner (2026-12-18): the cover on the Music page looks "burik, seperti
terzoom" (blurry, as if zoomed in).

Cause, measured live: a YouTube video playing in Chrome hands Windows a
thumbnail of **150 x 84 px** (PNG, 16:9). Chromium caps the artwork it gives
the media session at 150 px (`kMinImageSize = 71`, `kDesiredImageSize = 150`
in `content/browser/media/system_media_controls/system_media_controls_notifier.cc`;
`media_session_impl.cc` downloads it with `max_bitmap_size` = the desired
size). Vale then:

- draws the Music page cover as a 196 dip square, and `paint_art` cover-crops
  (the short side fills the square), so only the middle 84 x 84 shows: the
  sides of the frame are cut off ("zoomed");
- does not enlarge in `decode_art` (`factor >= 1` uses the frame as is), so the
  D2D bitmap brush stretches 84 px to 196 px with linear interpolation
  (2.3 times: "burik").

The crop dates from the first renderer commit (`2f08906`) and the per-size
decode from `a881c36`, both 2026-10-25; later commits only touched the
placeholder tile. This is not a regression. Vale cannot get a bigger picture: the browser picks the size, and
the media session carries no address of the original.

Other places the art is drawn:

- the compact notch (22 dip) crops the same way; at that size it is fine;
- the lyrics card scales the art to 128 x 128 without cropping
  (`decode_pixels` in `src/lyrics_card/window.rs`), so a wide picture is
  stretched out of shape in its 30 dip thumbnail.

## Behaviour

- **Music page, wide or tall picture** (long side more than 1.3 times the
  short side: a 16:9 or 4:3 video frame, a 9:16 one too): the whole picture
  shows, as large as fits in the cover square, centred. The rest of the
  rounded square is filled with a blurred, darkened copy of the same picture.
  This is option A of the mockup the owner saw (with the real 150 x 84
  thumbnail) and picked.
- **Pictures up to 1.3:1** (album covers; the demo's 240 x 192 art) are drawn
  as today: cropped to fill the square.
- **Enlarging:** every art decode that has to enlarge (the picture is smaller
  than the box) enlarges in WIC with high-quality cubic to the exact drawn
  size, instead of leaving the stretch to D2D's linear brush. Shrinking stays
  Fant, as today. A 150 px square cover in the 196 dip box is enlarged 1.3
  times this way; the wide one above too (150 px wide to 196).
- **Compact notch:** still crops (a whole 16:9 picture would be a 22 x 12
  sliver); it gets the cubic enlarging like every decode.
- **Lyrics card thumbnail:** cropped to its centre square before it is
  scaled, so it is no longer stretched. Its 16 x 16 colour sample keeps
  reading the whole picture.
- Unchanged: no art or undecodable art shows the music-note tile; the
  Settings preview (an accent tile, not the art); the demo scenes.

## Approaches

The look was decided with the owner on a mockup using the real thumbnail:

1. **A. Whole picture over a blurred copy of itself** (picked). The square
   stays, everything in the frame shows, enlarged 1.3 times instead of 2.3.
   Costs a second small decode and a blur, once per track.
2. B. Whole picture over one dark colour taken from it. Simpler; reads as
   letterbox bars.
3. C. The cover takes the picture's shape (196 x 110). Simplest; leaves empty
   room above and below the cover on the Music page.

Dropped: fetching a bigger picture online (no address in the media session,
and it would send what the user watches to a third party).

## Design (the builder's calls)

`src/ui/render.rs`:

- `shows_whole(w, h)`: long side > 1.3 x short side, checked in integers
  (`long * 10 > short * 13`) so 130 x 100 is exactly on the line and stays
  cropped. 1.3 keeps the demo art (1.25) and near-square covers cropped as
  today, and takes 4:3 (1.33) and 16:9 (1.78).
- The art cache key gains a kind: `ArtKind::Crop` (compact notch), `Fit` (the
  Music page picture), `Blurred` (its blurred copy). `ART_SLOTS` goes from 2 to
  3, so one track's three bitmaps stay decoded together. A new track still
  drops the old one's.
- `art_decode_size(w, h, pixels, whole)`: the short side fills the box, or,
  for `whole` and a picture `shows_whole` accepts, the long side does.
  `art_scaler(from, to)`: no scaler when equal, Fant to shrink, high-quality
  cubic to enlarge. No decode grows past 1024 px on its long side
  (`ART_DECODE_MAX`): a 1 x 20000 sliver is a few KB as a PNG, and today's
  code never enlarges, so enlarging must not turn it into a huge bitmap.
- The blurred copy: decoded with its short side at 48 px (`BLUR_SIDE`, the
  same whatever the box or DPI), blurred with `glass::box_blur3` radius 3
  (about 14 dip of blur over the 196 dip cover once D2D stretches it), RGB
  halved with `glass::grade(.., 1.0, 0.5)`, alpha set to 255 (a transparent
  picture reads as over black). Made into a bitmap with `bgra_bitmap`.
- `paint_art(area, radius, bytes, whole)`: the compact view passes `false`,
  the Music page `true`. When the Fit bitmap is whole (`drawn_whole`: its
  short side is below the box, which by construction happens only when
  `shows_whole` chose the whole picture at decode time): the blurred copy
  cover-fills the rounded square, then the picture fills `whole_rect` (as
  large as fits, centred) through an axis-aligned clip on that rect, so it
  never pokes out of the rounded corners whatever its shape. The brush is
  made before the clip is pushed, so nothing can return between push and pop.
  No blurred copy (its decode failed): the placeholder colour fills the
  square instead.

`src/lyrics_card/window.rs`:

- `centre_square(w, h)`: the largest centred square of a `w` x `h` picture.
- `decode_pixels` crops to it (a WIC clipper) before scaling, for the
  thumbnail only; the colour sample stays uncropped.

## Not in scope

- Art sharper than what the player sends.
- The lyrics card still decodes its thumbnail at 128 px and lets D2D shrink
  it to 30 dip.
- A demo scene with a wide picture (the owner checks with a real video).

## Done when

- Focused unit tests pass with `cargo test --locked <filter>` (the filters
  are named in the plan; never the full suite).
- A render test paints a wide picture on a whole cover and finds the
  picture's left-edge colour at the cover's left edge (not cropped) and a
  dark blurred band above it; a square picture still fills the square; the
  compact (crop) path still crops a wide picture.
- Hand check (owner): a YouTube video in Chrome, open the Music page: the
  whole frame shows over its blurred copy and looks less blurry than before;
  a song cover from Spotify or YouTube Music still fills the square; the
  notch art and the lyrics card thumbnail look right.
- Memory (at the finish): a note on the cause (Chrome's 150 px cap, the
  16:9 frame) and the 1.3 rule, linked from the index; the exe size of the
  change in `exe-size`.
