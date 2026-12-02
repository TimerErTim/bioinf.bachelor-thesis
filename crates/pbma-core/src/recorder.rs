//! Composite and thread-safe recorder combinators for parallel telemetry fan-out.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rayon::prelude::*;

use crate::World;
use crate::ports::Recorder;

/// Thread-safe wrapper around any [`Recorder`] allowing shared ownership
/// across [`MultiRecorder`] and post-run inspection.
///
/// Unlike `Rc<RefCell<R>>`, `SharedRecorder<R>` implements [`Send`] and
/// [`Sync`] whenever `R: Send`, making it compatible with parallel fan-out.
#[derive(Debug)]
pub struct SharedRecorder<R> {
    inner: Arc<Mutex<R>>,
}

impl<R> Clone for SharedRecorder<R> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<R> SharedRecorder<R> {
    /// Wraps a recorder in a thread-safe shared handle.
    #[must_use]
    pub fn new(recorder: R) -> Self {
        Self {
            inner: Arc::new(Mutex::new(recorder)),
        }
    }

    /// Creates a handle from an existing `Arc<Mutex<R>>`.
    #[must_use]
    pub fn from_arc(inner: Arc<Mutex<R>>) -> Self {
        Self { inner }
    }

    /// Clones the underlying `Arc<Mutex<R>>` handle.
    #[must_use]
    pub fn handle(&self) -> Arc<Mutex<R>> {
        Arc::clone(&self.inner)
    }

    /// Acquires the mutex guard on the wrapped recorder, recovering from
    /// poisoning only via standard `LockResult`.
    ///
    /// # Errors
    /// Returns [`PoisonError`] if a thread panicked while holding the lock.
    pub fn lock(&self) -> Result<MutexGuard<'_, R>, PoisonError<MutexGuard<'_, R>>> {
        self.inner.lock()
    }
}

impl<R: Recorder + Send> Recorder for SharedRecorder<R> {
    fn record(&mut self, tick: u64, world: &World) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.record(tick, world);
        }
    }
}

/// Composite [`Recorder`] that merges multiple [`Send`] recorders and invokes
/// them in parallel via `rayon`.
///
/// Because [`World`] is [`Sync`] and [`Recorder::record`] only receives an
/// immutable `&World` reference, all child recorders can extract metrics or
/// encode snapshots concurrently without locking against one another.
#[derive(Default)]
pub struct MultiRecorder {
    recorders: Vec<Box<dyn Recorder + Send>>,
}

impl MultiRecorder {
    /// Creates an empty [`MultiRecorder`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            recorders: Vec::new(),
        }
    }

    /// Builds a [`MultiRecorder`] from pre-boxed `Recorder + Send` instances.
    #[must_use]
    pub fn from_recorders(recorders: Vec<Box<dyn Recorder + Send>>) -> Self {
        Self { recorders }
    }

    /// Appends a recorder to the parallel fan-out list.
    pub fn push<R: Recorder + Send + 'static>(&mut self, recorder: R) -> &mut Self {
        self.recorders.push(Box::new(recorder));
        self
    }

    /// Appends a pre-boxed recorder to the parallel fan-out list.
    pub fn push_boxed(&mut self, recorder: Box<dyn Recorder + Send>) -> &mut Self {
        self.recorders.push(recorder);
        self
    }

    /// Builder-style helper appending a recorder.
    #[must_use]
    pub fn with<R: Recorder + Send + 'static>(mut self, recorder: R) -> Self {
        self.push(recorder);
        self
    }

    /// Number of merged child recorders.
    #[must_use]
    pub fn len(&self) -> usize {
        self.recorders.len()
    }

    /// Returns `true` if no child recorders are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.recorders.is_empty()
    }

    /// Consumes the [`MultiRecorder`] and returns the inner boxed recorders.
    #[must_use]
    pub fn into_recorders(self) -> Vec<Box<dyn Recorder + Send>> {
        self.recorders
    }
}

impl Recorder for MultiRecorder {
    fn record(&mut self, tick: u64, world: &World) {
        if self.recorders.len() <= 1 {
            for rec in &mut self.recorders {
                rec.record(tick, world);
            }
            return;
        }
        self.recorders
            .par_iter_mut()
            .for_each(|rec| rec.record(tick, world));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorldBuilder;
    use crate::model::{GasKey, Species, TraitVector};

    struct SumGasRecorder {
        samples: Vec<(u64, f64)>,
    }

    impl Recorder for SumGasRecorder {
        fn record(&mut self, tick: u64, world: &World) {
            let total: f64 = world.cells().iter().map(|c| c.env.total_gas_mass()).sum();
            self.samples.push((tick, total));
        }
    }

    struct SumPopRecorder {
        samples: Vec<(u64, f64)>,
    }

    impl Recorder for SumPopRecorder {
        fn record(&mut self, tick: u64, world: &World) {
            let total: f64 = world
                .cells()
                .iter()
                .flat_map(|c| c.populations.iter())
                .map(|(_, p)| p.amount.value())
                .sum();
            self.samples.push((tick, total));
        }
    }

    #[test]
    fn multi_recorder_invokes_all_children_in_parallel() {
        let world = WorldBuilder::new(4, 4)
            .gas(GasKey::O2, 5.0)
            .seed_species_everywhere(Species::new("sp", TraitVector::default()), 3.0)
            .build()
            .unwrap();

        let gas = SharedRecorder::new(SumGasRecorder {
            samples: Vec::new(),
        });
        let pop = SharedRecorder::new(SumPopRecorder {
            samples: Vec::new(),
        });

        let mut multi = MultiRecorder::new().with(gas.clone()).with(pop.clone());
        assert_eq!(multi.len(), 2);
        multi.record(0, &world);
        multi.record(1, &world);

        let gas_guard = gas.lock().unwrap();
        let pop_guard = pop.lock().unwrap();
        assert_eq!(gas_guard.samples.len(), 2);
        assert_eq!(pop_guard.samples.len(), 2);
        assert!((gas_guard.samples[0].1 - 80.0).abs() < 1e-12);
        assert!((pop_guard.samples[1].1 - 48.0).abs() < 1e-12);
    }
}
