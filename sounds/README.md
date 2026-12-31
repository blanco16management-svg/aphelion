# Where the sounds come from

Every sound in Aphelion is a piece of a recording. We picked only ones that their makers describe as something real: a keyboard, a glass, paper, a live swish. None was made for Aphelion by a computer. All of them are on [Freesound](https://freesound.org) and in the public domain ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)), so nobody has to be named. They are named here because it is their work.

| In Aphelion | The recording | By |
| --- | --- | --- |
| Tabs and buttons, Deep | [A low-profile keyboard](https://freesound.org/s/833612/) | bangcorrupt |
| Tabs and buttons, Soft | [A Gateron keyboard](https://freesound.org/s/665075/) | zrrion |
| Tabs and buttons, Crisp | [A keyboard with creamy switches](https://freesound.org/s/709460/) | Reina0613 |
| A download is done | A wine glass, [A5](https://freesound.org/s/255651/) and then [D6](https://freesound.org/s/255648/) | spectral9 |
| A bookmark | [A wine glass, F6](https://freesound.org/s/255668/) | spectral9 |
| A question | [Claves](https://freesound.org/s/368522/) | cabled_mess |
| A private window is erased | [Paper that is torn](https://freesound.org/s/343098/) | edsward |
| A window opens, and closes | [Live Swoosh 30](https://freesound.org/s/402260/) and [28](https://freesound.org/s/402262/) | s-cheremisinov |
| The line of light around an address closes | [A small case that its magnets pull shut](https://freesound.org/s/835523/) | Sadiquecat |
| A switch, on and off | [A small light switch](https://freesound.org/s/718692/) | ccovi |
| A step on a slider | [A toy with magnets](https://freesound.org/s/857285/) | dyingSatyr |
| You send words in the chat | The Gateron key, Live Swoosh 28 and the wine glass, F6 | the three above |
| Words arrive in the chat | Claves and the wine glass, F6 | the two above |

The keyboards were cut into single keys by [Patter](https://github.com/supernovaia/patter), which also lists where they come from. The others come from the CC0 part of [FSD50K](https://zenodo.org/records/4060432).

`make.py` cuts them: it trims, filters, levels and fades, and adds nothing. `python3 make.py <Patter's Packs> <the Freesound files>` makes all of them again. The last three in the list are cut by `small.py`, from the recordings the way Freesound plays them on its pages. `chat.py` puts the two sounds of the chat together from sounds that are already in this folder.

Setup uses the same keys at a softer level. Its finish, `ready.wav`, is a lower, shorter cut of the two glass taps in `done.wav`. Rebuild it from this directory with

```sh
ffmpeg -i done.wav -af 'asetrate=29400,aresample=44100,lowpass=f=3200,afade=in:st=0:d=0.005,afade=out:st=0.36:d=0.54,volume=0.82' -t 0.91 -map_metadata -1 -c:a pcm_s16le ready.wav
```
