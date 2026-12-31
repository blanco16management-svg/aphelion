# The film that opens Aphelion

`opening.mp4` plays once, the first time Aphelion is opened. It is 1920 × 1080 with sound, and its last picture is the logo in the middle, 396.5 pixels high.
`welcome.html` puts its own logo exactly there when the film ends (4.02 seconds in), so the two must change together.

`opening.wav` is the same sound for Windows, where a page may not play any before the first click:

    ffmpeg -i opening.mp4 -ac 1 -ar 44100 -c:a pcm_s16le -map_metadata -1 opening.wav

Both are made with code, without recordings by others. The programs are not in this repository.
