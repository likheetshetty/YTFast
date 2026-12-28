//! Measures `hear.rs` on JamendoLyrics, and shows the songs to the trainer:
//! see README.md. Not part of the app.
#![allow(dead_code)]
mod lyrics {
    pub use ytfast_core::lyrics::*;
}
mod stream {
    pub use ytfast_core::stream::*;
}
mod audio {
    use std::sync::Arc;
    pub fn decode(
        _: &Arc<crate::stream::SongData>,
        _: impl FnMut(u32, u16, &[f32]) -> bool,
    ) -> Result<(), ()> {
        Err(())
    }
}
#[path = "../../crates/ytfast-core/src/hear.rs"]
mod hear;
use hear::*;
use lyrics::{LyricLine, Lyrics, Word};
use serde_json::{Value, json};
use std::io::Read;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
fn each<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n = AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                loop {
                    let i = n.fetch_add(1, Relaxed);
                    if i >= items.len() {
                        break;
                    }
                    let r = f(&items[i]);
                    out.lock().unwrap().push((i, r));
                }
            });
        }
    });
    let mut o = out.into_inner().unwrap();
    o.sort_by_key(|x| x.0);
    o.into_iter().map(|x| x.1).collect()
}
fn seen(mp3: &str, rate: u32) -> (Vec<[f32; 80]>, f64) {
    let mut c = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-i",
            mp3,
            "-ac",
            "2",
            "-ar",
            &rate.to_string(),
            "-f",
            "f32le",
            "-",
        ])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut b = Vec::new();
    c.stdout.take().unwrap().read_to_end(&mut b).unwrap();
    let x: Vec<f32> = b
        .chunks_exact(4)
        .map(|q| f32::from_le_bytes(q.try_into().unwrap()))
        .collect();
    let t = std::time::Instant::now();
    let mut e = Ear::new(rate, 2);
    for q in x.chunks(2048) {
        e.hear(q)
    }
    let r = e.seen();
    (r, t.elapsed().as_secs_f64())
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "seen" => {
            let mut f: Vec<String> = std::fs::read_dir("jam/subsets")
                .unwrap()
                .flat_map(|d| std::fs::read_dir(d.unwrap().path().join("mp3")).unwrap())
                .map(|p| p.unwrap().path().display().to_string())
                .collect();
            f.sort();
            std::fs::create_dir_all("seen").unwrap();
            let items: Vec<(usize, String)> = f.into_iter().enumerate().collect();
            let t = each(&items, |(i, p)| {
                let (s, t) = seen(p, if i % 2 == 0 { 44100 } else { 48000 });
                let k = std::path::Path::new(p)
                    .file_stem()
                    .unwrap()
                    .to_str()
                    .unwrap();
                let b: Vec<u8> = s
                    .iter()
                    .flatten()
                    .flat_map(|v| ((v * 2000.0).clamp(-32000.0, 32000.0) as i16).to_le_bytes())
                    .collect();
                std::fs::write(format!("seen/{k}.i16"), b).unwrap();
                (s.len(), t)
            });
            println!(
                "{} songs, {:.2} h, {:.2} s of work a 4-minute song",
                t.len(),
                t.iter().map(|x| x.0).sum::<usize>() as f64 / 360000.,
                t.iter().map(|x| x.1).sum::<f64>() / t.iter().map(|x| x.0).sum::<usize>() as f64
                    * 24000.
            );
        }
        "fit" => {
            let cases: Vec<Value> =
                serde_json::from_str(&std::fs::read_to_string("cases.json").unwrap()).unwrap();
            let tag = &a[2];
            let mut sets: Vec<(String, Fit, Fit)> = vec![("now".into(), BY_WORD, BY_LINE)];
            let secs: f64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(0.);
            let nets: Vec<Vec<u8>> = (0..5)
                .map(|f| std::fs::read(format!("bins/{tag}-{f}.bin")).unwrap())
                .collect();
            let cpu = Mutex::new((0.0, 0usize));
            let heard: Vec<Heard> = each(&cases, |c| {
                let b = std::fs::read(format!("seen/{}.i16", c["k"].as_str().unwrap())).unwrap();
                let s: Vec<[f32; 80]> = b
                    .chunks_exact(160)
                    .map(|r| {
                        std::array::from_fn(|i| {
                            i16::from_le_bytes([r[2 * i], r[2 * i + 1]]) as f32 / 2000.0
                        })
                    })
                    .collect();
                let t = std::time::Instant::now();
                let h = Heard::of(&s, &nets[c["fold"].as_u64().unwrap() as usize]);
                let mut g = cpu.lock().unwrap();
                g.0 += t.elapsed().as_secs_f64();
                g.1 += s.len();
                h
            });
            {
                let g = cpu.lock().unwrap();
                println!(
                    "network: {:.2} s a 4-minute song",
                    g.0 / g.1 as f64 * 24000.
                );
            }
            let idx: Vec<usize> = (0..cases.len()).collect();
            let run = |w: &Fit, l: &Fit, kind: &str| -> Vec<[f64; 7]> {
                each(&idx, |i| {
                    let c = &cases[*i];
                    score(c, kind, &heard[*i], if kind == "line" { l } else { w })
                })
                .into_iter()
                .flatten()
                .collect()
            };
            let mean = |v: &Vec<[f64; 7]>| -> [f64; 7] {
                std::array::from_fn(|k| v.iter().map(|x| x[k]).sum::<f64>() / v.len() as f64)
            };
            let show = |n: &str, m: [f64; 7]| {
                println!(
                    "{n:16} mean {:.3} median {:.3} <.1 {:.0}% <.2 {:.0}% <.3 {:.0}% >.5 {:.1}% ends {:.3}",
                    m[0],
                    m[1],
                    m[2] * 100.,
                    m[3] * 100.,
                    m[4] * 100.,
                    m[5] * 100.,
                    m[6]
                )
            };
            let t = std::time::Instant::now();
            for k in ["word", "line", "clean"] {
                show(
                    &format!("{k} before"),
                    mean(
                        &each(&idx, |i| before(&cases[*i], k))
                            .into_iter()
                            .flatten()
                            .collect(),
                    ),
                );
                show(&format!("{k} heard"), mean(&run(&BY_WORD, &BY_LINE, k)));
            }
            if std::env::var("DEAF").is_ok() {
                let (mut w, mut l) = (BY_WORD, BY_LINE);
                w.sound = 0.0;
                l.sound = 0.0;
                show("word, no letters", mean(&run(&w, &l, "word")));
                show("line, no letters", mean(&run(&w, &l, "line")));
            }
            for k in ["word", "line"] {
                let b: Vec<_> = each(&idx, |i| before(&cases[*i], k))
                    .into_iter()
                    .flatten()
                    .collect();
                let a = run(&BY_WORD, &BY_LINE, k);
                let n = b.len();
                let w = b.iter().zip(&a).filter(|(b, a)| a[0] > b[0] + 0.03).count();
                let g = b.iter().zip(&a).filter(|(b, a)| a[0] < b[0] - 0.03).count();
                let m = b
                    .iter()
                    .zip(&a)
                    .map(|(b, a)| a[0] - b[0])
                    .fold(0.0, f64::max);
                println!("{k}: of {n} better {g}, worse {w}, most {m:.2} s");
            }
            println!(
                "fits: {:.3} s each",
                t.elapsed().as_secs_f64() * 8. / (cases.len() as f64 * 5.)
            );
            if secs > 0.0 {
                let kind = a[4].as_str();
                let seed: u64 = a[5].parse().unwrap();
                let mut r = seed * 7919 + 1;
                let mut next = || {
                    r ^= r << 13;
                    r ^= r >> 7;
                    r ^= r << 17;
                    r as usize
                };
                let mut best = if kind == "line" { BY_LINE } else { BY_WORD };
                let val = |f: &Fit| {
                    if kind == "line" {
                        let m = mean(&run(f, f, "line"));
                        m[0] + m[1] - 0.3 * m[3]
                    } else {
                        let m = mean(&run(f, f, "word"));
                        let c = mean(&run(f, f, "clean"));
                        m[0] + m[1] - 0.3 * m[3] + 0.5 * c[0]
                    }
                };
                let mut v = val(&best);
                let t = std::time::Instant::now();
                let mut n = 0;
                while t.elapsed().as_secs_f64() < secs {
                    let mut f = best;
                    for _ in 0..1 + next() % 3 {
                        let q = [0.6f32, 0.75, 0.87, 1.15, 1.33, 1.7][next() % 6];
                        match next() % 8 {
                            0 => f.begins *= q,
                            1 => f.line *= q,
                            2 => f.sound *= q,
                            3 => f.first *= q,
                            4 => f.other *= q,
                            5 => f.furthest = (f.furthest * q).min(2.5),
                            6 => f.song *= q,
                            _ => f.floor *= q,
                        }
                    }
                    let x = val(&f);
                    n += 1;
                    if x < v {
                        v = x;
                        best = f
                    }
                }
                println!("{n} tries {best:?}");
                sets.push(("best".into(), best, best));
                show(
                    "best",
                    mean(&run(
                        &best,
                        &best,
                        if kind == "line" { "line" } else { "word" },
                    )),
                );
                if kind != "line" {
                    show("best clean", mean(&run(&best, &best, "clean")))
                }
                let mut w: Vec<(f64, &str)> = idx
                    .iter()
                    .flat_map(|i| {
                        score(
                            &cases[*i],
                            if kind == "line" { "line" } else { "word" },
                            &heard[*i],
                            &best,
                        )
                        .into_iter()
                        .map(|x| (x[0], cases[*i]["k"].as_str().unwrap()))
                    })
                    .collect();
                w.sort_by(|a, b| b.0.total_cmp(&a.0));
                println!("worst {:?}", &w[..8]);
            }
        }
        _ => {}
    }
    let _ = json!(0);
}
fn song(c: &Value, kind: &str, seed: usize) -> (Lyrics, Vec<(f64, f64)>) {
    let f = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect::<Vec<f64>>()
    };
    let t = f(&c["t"]);
    let e = f(&c["e"]);
    let p = match kind {
        "word" => f(&c["p"][seed]),
        "clean" => t.clone(),
        _ => vec![],
    };
    let st = if kind == "line" {
        f(&c["st"][seed])
    } else {
        vec![]
    };
    let ws: Vec<&str> = c["w"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    let ls = c["l"].as_array().unwrap();
    let ms = |s: f64| (s * 1000.).round() as u64;
    let mut lines = vec![];
    for (i, l) in ls.iter().enumerate() {
        let ix: Vec<usize> = l
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_u64().unwrap() as usize)
            .collect();
        let mut text = String::new();
        let mut words = vec![];
        for &j in &ix {
            if !text.is_empty() {
                text.push(' ')
            }
            let from = text.len();
            text.push_str(ws[j]);
            if kind != "line" {
                let end = p
                    .get(j + 1)
                    .copied()
                    .unwrap_or(p[j] + 0.4)
                    .min(p[j] + e[j] - t[j])
                    .max(p[j]);
                words.push(Word {
                    start_ms: ms(p[j]),
                    end_ms: ms(end),
                    from,
                    to: text.len(),
                })
            }
        }
        let s = if kind == "line" {
            ms(st[i])
        } else {
            words[0].start_ms
        };
        let en = if kind == "line" {
            st.get(i + 1).map(|x| ms(*x))
        } else {
            words.last().map(|w| w.end_ms)
        };
        lines.push(LyricLine {
            start_ms: Some(s),
            end_ms: en,
            text,
            words,
        });
    }
    (
        Lyrics {
            lines,
            synced: true,
            source: "x".into(),
            timed_words: kind != "line",
            ..Default::default()
        },
        t.into_iter().zip(e).collect(),
    )
}
fn errors(l: &Lyrics, t: &[(f64, f64)]) -> [f64; 7] {
    let w: Vec<&Word> = l.lines.iter().flat_map(|l| &l.words).collect();
    assert_eq!(w.len(), t.len());
    let mut d: Vec<f64> = w
        .iter()
        .zip(t)
        .map(|(w, t)| (w.start_ms as f64 / 1000. - t.0).abs())
        .collect();
    let n = d.len() as f64;
    let en = w
        .iter()
        .zip(t)
        .map(|(w, t)| (w.end_ms as f64 / 1000. - t.1).abs())
        .sum::<f64>()
        / n;
    let s = |x: f64| d.iter().filter(|v| **v <= x).count() as f64 / n;
    let r = [
        d.iter().sum::<f64>() / n,
        0.,
        s(0.1),
        s(0.2),
        s(0.3),
        1. - s(0.5),
        en,
    ];
    d.sort_by(f64::total_cmp);
    [r[0], d[d.len() / 2], r[2], r[3], r[4], r[5], r[6]]
}
fn before(c: &Value, kind: &str) -> Vec<[f64; 7]> {
    (0..if kind == "clean" { 1 } else { 2 })
        .map(|s| {
            let (mut l, t) = song(c, kind, s);
            lyrics::estimate_words(&mut l.lines);
            errors(&l, &t)
        })
        .collect()
}
fn score(c: &Value, kind: &str, h: &Heard, f: &Fit) -> Vec<[f64; 7]> {
    (0..if kind == "clean" { 1 } else { 2 })
        .map(|s| {
            let (mut l, t) = song(c, kind, s);
            if !h.fit_with(&mut l, f) {
                lyrics::estimate_words(&mut l.lines)
            }
            errors(&l, &t)
        })
        .collect()
}
