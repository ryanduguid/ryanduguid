# Mutation score (README parsing)

Measured locally on 2026-12-13 UTC at [dc4d63121dca7f8121101c38724473b55da968de](https://github.com/ryanduguid/ryanduguid/commit/dc4d63121dca7f8121101c38724473b55da968de) · [tools/readme-check/src/readme.rs](https://github.com/ryanduguid/ryanduguid/blob/dc4d63121dca7f8121101c38724473b55da968de/tools/readme-check/src/readme.rs).

**97.8%** from 90 caught, 2 missed and 0 timed out. Excluded for compilation errors in the mutated source · 1.

Selected tests passed in both the clean run and the baseline · 8.

| Mutation | Outcome |
| --- | --- |
| `src/readme.rs:7:5: replace visible -> String with String::new()` | CaughtMutant |
| `src/readme.rs:7:5: replace visible -> String with "xyzzy".into()` | CaughtMutant |
| `src/readme.rs:10:23: replace && with \|\| in visible` | CaughtMutant |
| `src/readme.rs:10:12: delete ! in visible` | CaughtMutant |
| `src/readme.rs:11:22: delete ! in visible` | CaughtMutant |
| `src/readme.rs:22:20: delete ! in visible` | CaughtMutant |
| `src/readme.rs:27:16: delete ! in visible` | CaughtMutant |
| `src/readme.rs:30:29: replace + with - in visible` | CaughtMutant |
| `src/readme.rs:30:29: replace + with * in visible` | CaughtMutant |
| `src/readme.rs:31:25: delete ! in visible` | CaughtMutant |
| `src/readme.rs:41:5: replace links -> Vec<String> with vec![]` | CaughtMutant |
| `src/readme.rs:41:5: replace links -> Vec<String> with vec![String::new()]` | CaughtMutant |
| `src/readme.rs:41:5: replace links -> Vec<String> with vec!["xyzzy".into()]` | CaughtMutant |
| `src/readme.rs:43:31: replace && with \|\| in links` | CaughtMutant |
| `src/readme.rs:43:12: delete ! in links` | CaughtMutant |
| `src/readme.rs:43:34: delete ! in links` | CaughtMutant |
| `src/readme.rs:51:5: replace first_word -> String with String::new()` | CaughtMutant |
| `src/readme.rs:51:5: replace first_word -> String with "xyzzy".into()` | CaughtMutant |
| `src/readme.rs:59:5: replace line_targets -> Vec<String> with vec![]` | CaughtMutant |
| `src/readme.rs:59:5: replace line_targets -> Vec<String> with vec![String::new()]` | CaughtMutant |
| `src/readme.rs:59:5: replace line_targets -> Vec<String> with vec!["xyzzy".into()]` | CaughtMutant |
| `src/readme.rs:61:30: replace + with - in line_targets` | CaughtMutant |
| `src/readme.rs:61:30: replace + with * in line_targets` | CaughtMutant |
| `src/readme.rs:73:46: replace && with \|\| in line_targets` | CaughtMutant |
| `src/readme.rs:73:42: replace > with == in line_targets` | CaughtMutant |
| `src/readme.rs:73:42: replace > with < in line_targets` | CaughtMutant |
| `src/readme.rs:73:42: replace > with >= in line_targets` | MissedMutant |
| `src/readme.rs:73:68: replace - with + in line_targets` | CaughtMutant |
| `src/readme.rs:73:68: replace - with / in line_targets` | CaughtMutant |
| `src/readme.rs:75:37: replace + with - in line_targets` | CaughtMutant |
| `src/readme.rs:75:37: replace + with * in line_targets` | CaughtMutant |
| `src/readme.rs:79:25: replace == with != in line_targets` | CaughtMutant |
| `src/readme.rs:92:5: replace slug -> String with String::new()` | CaughtMutant |
| `src/readme.rs:92:5: replace slug -> String with "xyzzy".into()` | CaughtMutant |
| `src/readme.rs:97:13: delete match arm ' ' in slug` | CaughtMutant |
| `src/readme.rs:98:18: replace match guard c.is_alphanumeric() \|\| c == '-' \|\| c == '_' with true in slug` | CaughtMutant |
| `src/readme.rs:98:18: replace match guard c.is_alphanumeric() \|\| c == '-' \|\| c == '_' with false in slug` | CaughtMutant |
| `src/readme.rs:98:50: replace \|\| with && in slug` | CaughtMutant |
| `src/readme.rs:98:38: replace \|\| with && in slug` | CaughtMutant |
| `src/readme.rs:98:43: replace == with != in slug` | CaughtMutant |
| `src/readme.rs:98:55: replace == with != in slug` | CaughtMutant |
| `src/readme.rs:106:5: replace has_heading -> bool with true` | CaughtMutant |
| `src/readme.rs:106:5: replace has_heading -> bool with false` | CaughtMutant |
| `src/readme.rs:107:53: replace == with != in has_heading` | CaughtMutant |
| `src/readme.rs:110:13: replace && with \|\| in has_heading` | CaughtMutant |
| `src/readme.rs:109:13: replace && with \|\| in has_heading` | CaughtMutant |
| `src/readme.rs:110:38: replace == with != in has_heading` | MissedMutant |
| `src/readme.rs:124:5: replace ozzit_counts -> Option<(u32, u32)> with None` | CaughtMutant |
| `src/readme.rs:124:5: replace ozzit_counts -> Option<(u32, u32)> with Some((0, 0))` | CaughtMutant |
| `src/readme.rs:124:5: replace ozzit_counts -> Option<(u32, u32)> with Some((0, 1))` | CaughtMutant |
| `src/readme.rs:124:5: replace ozzit_counts -> Option<(u32, u32)> with Some((1, 0))` | CaughtMutant |
| `src/readme.rs:124:5: replace ozzit_counts -> Option<(u32, u32)> with Some((1, 1))` | CaughtMutant |
| `src/readme.rs:124:47: replace != with == in ozzit_counts` | CaughtMutant |
| `src/readme.rs:129:31: replace - with + in ozzit_counts` | CaughtMutant |
| `src/readme.rs:129:31: replace - with / in ozzit_counts` | CaughtMutant |
| `src/readme.rs:130:41: replace - with + in ozzit_counts` | CaughtMutant |
| `src/readme.rs:130:41: replace - with / in ozzit_counts` | CaughtMutant |
| `src/readme.rs:131:30: replace + with - in ozzit_counts` | CaughtMutant |
| `src/readme.rs:131:30: replace + with * in ozzit_counts` | CaughtMutant |
| `src/readme.rs:142:5: replace counts_before -> Vec<u32> with vec![]` | CaughtMutant |
| `src/readme.rs:142:5: replace counts_before -> Vec<u32> with vec![0]` | CaughtMutant |
| `src/readme.rs:142:5: replace counts_before -> Vec<u32> with vec![1]` | CaughtMutant |
| `src/readme.rs:149:5: replace calculator_counts -> Vec<u32> with vec![]` | CaughtMutant |
| `src/readme.rs:149:5: replace calculator_counts -> Vec<u32> with vec![0]` | CaughtMutant |
| `src/readme.rs:149:5: replace calculator_counts -> Vec<u32> with vec![1]` | CaughtMutant |
| `src/readme.rs:158:5: replace calculator_breakdown -> Option<(u32, u32, u32)> with None` | CaughtMutant |
| `src/readme.rs:158:5: replace calculator_breakdown -> Option<(u32, u32, u32)> with Some((0, 0, 0))` | CaughtMutant |
| `src/readme.rs:158:5: replace calculator_breakdown -> Option<(u32, u32, u32)> with Some((0, 0, 1))` | CaughtMutant |
| `src/readme.rs:158:5: replace calculator_breakdown -> Option<(u32, u32, u32)> with Some((0, 1, 0))` | CaughtMutant |
| `src/readme.rs:158:5: replace calculator_breakdown -> Option<(u32, u32, u32)> with Some((0, 1, 1))` | CaughtMutant |
| `src/readme.rs:158:5: replace calculator_breakdown -> Option<(u32, u32, u32)> with Some((1, 0, 0))` | CaughtMutant |
| `src/readme.rs:158:5: replace calculator_breakdown -> Option<(u32, u32, u32)> with Some((1, 0, 1))` | CaughtMutant |
| `src/readme.rs:158:5: replace calculator_breakdown -> Option<(u32, u32, u32)> with Some((1, 1, 0))` | CaughtMutant |
| `src/readme.rs:158:5: replace calculator_breakdown -> Option<(u32, u32, u32)> with Some((1, 1, 1))` | CaughtMutant |
| `src/readme.rs:165:34: replace + with - in calculator_breakdown` | CaughtMutant |
| `src/readme.rs:165:34: replace + with * in calculator_breakdown` | CaughtMutant |
| `src/readme.rs:172:43: replace + with - in calculator_breakdown` | CaughtMutant |
| `src/readme.rs:172:43: replace + with * in calculator_breakdown` | CaughtMutant |
| `src/readme.rs:182:47: delete ! in calculator_breakdown` | CaughtMutant |
| `src/readme.rs:190:5: replace parse_ascii_u32 -> Option<u32> with None` | CaughtMutant |
| `src/readme.rs:190:5: replace parse_ascii_u32 -> Option<u32> with Some(0)` | CaughtMutant |
| `src/readme.rs:190:5: replace parse_ascii_u32 -> Option<u32> with Some(1)` | CaughtMutant |
| `src/readme.rs:190:23: replace && with \|\| in parse_ascii_u32` | CaughtMutant |
| `src/readme.rs:190:6: delete ! in parse_ascii_u32` | CaughtMutant |
| `src/readme.rs:196:5: replace trailing_u32 -> Option<u32> with None` | CaughtMutant |
| `src/readme.rs:196:5: replace trailing_u32 -> Option<u32> with Some(0)` | CaughtMutant |
| `src/readme.rs:196:5: replace trailing_u32 -> Option<u32> with Some(1)` | CaughtMutant |
| `src/readme.rs:196:31: replace - with + in trailing_u32` | CaughtMutant |
| `src/readme.rs:196:31: replace - with / in trailing_u32` | CaughtMutant |
| `src/readme.rs:197:15: replace == with != in trailing_u32` | CaughtMutant |
| `src/readme.rs:200:30: replace - with + in trailing_u32` | CaughtMutant |
| `src/readme.rs:200:30: replace - with / in trailing_u32` | CaughtMutant |
| `src/readme.rs:202:9: replace && with \|\| in trailing_u32` | Unviable |

Rust mutation score v1 uses 100 × caught / (caught + missed + timed out), rounded down to one decimal place. No viable mutants gives N/A. Only the named production file is in scope. No extra exclusions.

## Reproduce the measurement

Use a disposable checkout of the measured commit on Linux x86-64 with Rust 1.100.1 and cargo-mutants 27.1.0. The run used default features and offline dependencies. The command temporarily changes the selected source file.

~~~sh
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_TERM_COLOR=never RUST_TEST_THREADS=1
cd tools/readme-check
cargo test --locked -p readme-check --bin=readme-check readme::tests::
cargo mutants --no-config --no-shuffle --package readme-check --file src/readme.rs --cargo-arg=--locked --cargo-arg=--bin=readme-check --cargo-test-arg=readme::tests:: --in-place --timeout 90
~~~

## Updates

This is the last verified result for the scope above. To refresh it, run the manual mutation workflow on the default branch, check the evidence and submit the report and badge together for review. A failed run leaves the last verified result in place.
