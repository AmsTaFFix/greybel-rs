use std::marker::PhantomData;
use std::time::Duration;

use greybel_interpreter::Vm;

struct Stopwatch<W> {
    last_restart: Duration,
    marker: PhantomData<W>,
}

pub(in crate::game) fn elapsed_ms<W: 'static>(vm: &Vm) -> Option<u128> {
    let now = vm.clock().now();

    vm.host_data::<Stopwatch<W>>()
        .map(|watch| now.saturating_sub(watch.last_restart).as_millis())
}

pub(in crate::game) fn restart<W: 'static>(vm: &mut Vm) {
    let now = vm.clock().now();

    restart_at::<W>(vm, now);
}

pub(in crate::game) fn restart_at<W: 'static>(vm: &mut Vm, at: Duration) {
    vm.host_data_or_insert_with(|| Stopwatch::<W> {
        last_restart: at,
        marker: PhantomData,
    })
    .last_restart = at;
}
