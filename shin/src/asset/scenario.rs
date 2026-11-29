use std::sync::Arc;

use shin_core::format::scenario::Scenario;

use crate::asset::system::{Asset, AssetDataAccessor, AssetLoadContext};

impl Asset for Scenario {
    type Args = ();

    async fn load(
        _context: &Arc<AssetLoadContext>,
        _args: (),
        _name: &str,
        data: AssetDataAccessor,
    ) -> anyhow::Result<Self> {
        let (script, moved) = crate::asset::script_patches::patched(data.read_all().await);
        let mut scenario = Scenario::new(script.into())?;
        let mut texts = crate::asset::texts::get();
        // a story patch moved the code: the keys naming places in it (choices, chapter titles) follow it
        if let (Some(texts), Some(moved)) = (&mut texts, &moved) {
            Arc::make_mut(texts).move_addresses(moved);
        }
        scenario.set_texts(texts);
        Ok(scenario)
    }
}
