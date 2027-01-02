# What words mean

`src/sense.bin` is the small model that sorts tabs: about 51,000 English and Swedish words with 64 small numbers each, 2 MB in all. Words that have to do with each other have numbers alike, in both languages.

It is made by `make.rs` from two things:

| From | By | License |
| --- | --- | --- |
| [Aligned word vectors](https://fasttext.cc/docs/en/aligned-vectors.html) for English and Swedish, the most common words of each | fastText (Facebook, Inc.): P. Bojanowski, E. Grave, A. Joulin, T. Mikolov, *Enriching Word Vectors with Subword Information*, and A. Joulin and others, *Loss in Translation: Learning Bilingual Word Mapping with a Retrieval Criterion* | [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) |
| `topics.txt`, what people have tabs about | Aphelion | GPL-3.0 |

What was changed: most words were left out, the numbers were turned so that topics stand apart, and 300 numbers a word became 64 small ones. Because it is made from fastText's vectors, `src/sense.bin` is under CC BY-SA 3.0 too.

How well it sorts is measured with the files in `test/tabs`.
