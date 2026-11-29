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
        let script = crate::asset::script_patches::patched(data.read_all().await);
        let mut scenario = Scenario::new(script.into())?;
        if let Some(texts) = crate::asset::texts::get() {
            texts.apply_to_info_tables(scenario.info_tables_mut());
        }
        Ok(scenario)
    }
}
