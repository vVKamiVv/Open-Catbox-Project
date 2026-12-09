This directory holds files used by ignored layout tests in `shin-core` (`shin-core/src/layout/message_text_layouter/tests/`):

- `newrodin-medium.fnt` and `newrodin-bold.fnt` (game fonts)
- `layout_dumps/ep1.cbor.zst` through `ep4.cbor.zst` (layout dumps)

They are not committed to the repository because they are large binary files and include copyrighted game assets. Once
placed here, run those tests with `cargo test -p shin-core -- --ignored`.
