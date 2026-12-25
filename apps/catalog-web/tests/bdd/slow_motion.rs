use crate::CatalogWebWorld;
use cucumber::{
    World as _,
    codegen::{
        LocalBoxFuture, StepConstructor as _, WorldInventory, inventory,
    },
    step::{Collection, Context},
};
use std::sync::LazyLock;

use super::delay::after_step;

static ORIGINAL_STEPS: LazyLock<Collection<CatalogWebWorld>> =
    LazyLock::new(CatalogWebWorld::collection);

pub fn collection() -> Collection<CatalogWebWorld> {
    let mut steps = Collection::new();
    // Keep every original expression and source location, including ambiguity detection.
    for entry in inventory::iter::<<CatalogWebWorld as WorldInventory>::Given> {
        let (location, regex, _) = entry.inner();
        steps = steps.given(Some(location), regex(), run);
    }
    for entry in inventory::iter::<<CatalogWebWorld as WorldInventory>::When> {
        let (location, regex, _) = entry.inner();
        steps = steps.when(Some(location), regex(), run);
    }
    for entry in inventory::iter::<<CatalogWebWorld as WorldInventory>::Then> {
        let (location, regex, _) = entry.inner();
        steps = steps.then(Some(location), regex(), run);
    }
    steps
}

fn run(
    world: &mut CatalogWebWorld,
    context: Context,
) -> LocalBoxFuture<'_, ()> {
    Box::pin(async move {
        let delay = world.step_delay;
        let step = *ORIGINAL_STEPS
            .find(&context.step)
            .expect("unambiguous registered step")
            .expect("original registered step")
            .0;
        after_step(step(world, context), delay).await;
    })
}
