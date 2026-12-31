# The film that opens Aphelion

`opening.mp4` plays once, the first time Aphelion is opened. It is 1920 × 1080 with sound, and its last picture is the logo in the middle, 396.5 pixels high.
`welcome.html` puts its own logo exactly there when the film ends (4.02 seconds in), so the two must change together.

`opening.wav` is the same sound for Windows, where a page may not play any before the first click:

    ffmpeg -i opening.mp4 -ac 1 -ar 44100 -c:a pcm_s16le -map_metadata -1 opening.wav

## Where the pictures come from

Every world in it starts from real footage, which is then redrawn as points of light or in one strong color. Nothing is made with AI. The programs that draw it are not in this repository.

| World | From |
| --- | --- |
| The sun behind the moon | NASA, the total solar eclipse in Mazatlán |
| The edge of the Earth, the aurora, the hurricane | NASA, "Earth in 4K, Expedition 65 Edition", jsc2022m000172 |
| Sea, sparks, eye, clock, crossing, towers, roundabout | [Mixkit](https://mixkit.co/license/), clips 2091, 4426, 18261, 28897, 4401, 49845 and 42040, all under the Stock Video Free License, which allows changing them and passing them on |

NASA has nothing to do with Aphelion and does not recommend it.

## Where the sound comes from

The drums, the wind, the rising tone, the sun and the last chord are made with code. Below them are recordings from Wikimedia Commons, all in the public domain or CC0: Spacebackground, Storm thunderbolts, Country night noise, Shaking coins in palm, Clock ticking, Car on cobblestone, Aggressive electric buzzing, 1 minute at the alexa mall in berlin, and Large crowd, medium distance (eguobyte).

The film as a whole may be passed on together with Aphelion. The footage in it stays under the terms of the people it comes from.
