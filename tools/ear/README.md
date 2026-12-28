# YTFast's ear

`crates/ytfast-core/src/ear.bin` (67 KB) is the small network that hears
where words are sung (`hear.rs`). This is how it was made and measured (28
December 2026), to do it again. Nothing here is part of the app.

## What it learned from

[JamendoLyrics](https://huggingface.co/datasets/jamendolyrics/jamendolyrics):
79 songs in English, German, French and Spanish (4.7 hours) whose every word
people timed. Its times are under the MIT licence; the songs are their
artists', under Creative Commons licences, most of them non-commercial. No
song, and no part of one, is in YTFast or in this repository.

## Making it

In a folder of its own, outside the repository, with the dataset in `jam/`
(410 MB):

1. `measure.rs seen` writes what `hear.rs` sees of each song to `seen/`, so
   the network learns from the app's own eyes. It is one program: a small
   crate with `ytfast-core` and `serde_json`, its `#[path]` set to `hear.rs`.
2. `TAG=a python3 train.py N` for N from 0 to 4 (PyTorch, on a Mac's graphics
   chip: a minute and a half for all five at once) teaches five networks,
   each on four fifths of the songs, to be measured on the rest.
3. `python3 train.py relabel a lab` asks them where each letter of each word
   is sung; `LAB=lab SH=2 TAG=b python3 train.py N` teaches five again by
   that ("sounds" goes from 0.29 to 0.56). Twice is enough.
4. `python3 train.py 5` teaches the one that ships, on every song:
   `bins/b-5.bin` is `ear.bin`.

## Measuring it

`measure.rs fit b` puts real mistakes into the songs' true times, mends them
with `hear.rs`, each song heard by a network that never learned from it, and
says how far the words are off. `cases.json` holds the songs' true times and
those mistakes (what is in it: `song` in `measure.rs`; not kept here, as it has
the songs' words). The mistakes were measured on 40 well-known songs, whose lyrics as YTFast chose them were set
against [AMLL TTML DB](https://github.com/amll-dev/amll-ttml-db) (CC0: some
3,500 songs timed word by word by hand and reviewed) by `compare.py`. With
`fit b 50 line 1` it looks for better numbers for `Fit`, for 50 seconds.

| 158 trials | typical miss | within 0.2 s | over 0.5 s |
|---|---|---|---|
| Timed by the word, as found | 0.18 s | 59% | 8.9% |
| ... heard | 0.06 s | 83% | 4.9% |
| Timed by the line, as found | 0.28 s | 43% | 24% |
| ... heard | 0.10 s | 68% | 14% |
| Already right | 0 | 100% | 0% |
| ... heard | 0.02 s | 98% | 0.2% |

By the word 102 trials came out better and 2 worse (by 0.08 s at most); by
the line 132 and 10 (0.32 s at most). With no letter known (a script `hear.rs`
cannot read) 0.08 and 0.22 s are left. A network three times as large, or one
taught with voices shifted, was no better: more songs would be.
