# 既知の不具合
- 闘技場の中央部の地面が、少しだけ低い。
- タルを破壊するとエラーが出る。
ログの抜粋
2026-12-11T05:20:58.167935Z  INFO kaken::gameplay::breakable: [Breakable] barrel broken: root=1064v1 hit=Vec3(-2.4310532, -7.253748, 7.782873)

thread 'main' (36020) panicked at C:\\Users\\teru0\\.cargo\\registry\\src\\index.crates.io-1949cf8c6b5b557f\\bevy_hanabi-0.19.0\\src\\render\\mod.rs:2232:52:
Vertex buffer layout not present
stack backtrace:
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.
