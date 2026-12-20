//! Run the checked-in Tyle suite against isolated synthetic previews.
mod preview;

use preview::*;
use std::{error::Error, path::Path};
use tyle::{
    Arguments, HostFn, Module, Runtime, Trap, Tyle, Value, Vm,
    vm::{Frame, Slot, TraceFrame},
};

// Generate typed imports from Rust. Failed operations trap at the calling
// script line instead of allowing the case to continue with stale state.
fn import<A: Arguments, T: Tyle>(
    name: &'static str,
    _: impl HostFn<A, Output = Result<T, String>>,
) -> String {
    let params = A::names()
        .iter()
        .enumerate()
        .map(|(i, t)| format!("a{i}:{t}"))
        .collect::<Vec<_>>()
        .join(",");
    format!("import fn {name}({params})->{};", T::name())
}

fn grant<A: Arguments, T: Tyle, F: HostFn<A, Output = Result<T, String>>>(
    module: &Module,
    runtime: &mut Runtime,
    name: &'static str,
    mut function: F,
) -> Result<(), Trap> {
    let params = F::parameters(module.registry())?;
    let result = T::ty(module.registry())?;
    let module = module.clone();
    runtime.grant(name, &params, result, 100, move |heap, args| {
        let output = function.start(&module, heap, args)?.map_err(|error| {
            eprintln!("{name}: {error}");
            Trap::HostError
        })?;
        output.write(&module, heap)
    });
    Ok(())
}

fn expect(condition: bool) -> Result<(), String> {
    condition
        .then_some(())
        .ok_or_else(|| "assertion failed".into())
}

macro_rules! bindings {
    ($($name:ident),+) => {
        fn declarations() -> String {
            [Fixture::declaration(), Action::declaration(), State::declaration(),
             $(import(stringify!($name), $name)),+].join("\n")
        }
        fn install(module: &Module, runtime: &mut Runtime) -> Result<(), Trap> {
            runtime.bind_registry(module.registry())?;
            $(grant(module, runtime, stringify!($name), $name)?;)+
            runtime.link(module)
        }
    }
}
bindings!(
    mount,
    click,
    fill,
    advance,
    inject,
    inspect,
    has_text,
    has_control,
    preceding_text,
    expect
);

fn main() -> Result<(), Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/recipes/ui/vault.tyl");
    let mut source = std::fs::read_to_string(&path)?;
    let script_len = source.len();
    source.push('\n');
    source.push_str(&declarations());
    let (module, names) = Module::compile_with_tests(&source)
        .map_err(|e| format!("{}: {e}", location(&source, e.span.start)))?;
    let filter = std::env::args()
        .nth(1)
        .unwrap_or_default()
        .replace(' ', "_");
    let mut passed = 0;
    let mut failed = 0;
    for name in names.into_iter().filter(|n| n.contains(&filter)) {
        reset();
        let mut slots = vec![Slot::default(); module.slots_for_depth(64).ok_or(Trap::SlotLimit)?];
        let mut frames = [Frame::default(); 64];
        let mut trace = [TraceFrame::default(); 64];
        let mut vm = Vm::new(&module, &mut slots, &mut frames);
        vm.set_trace_buffer(&mut trace);
        install(&module, &mut vm.runtime)?;
        match vm.call(&name, &[], 100_000) {
            Ok(Value::Bool(true)) => {
                println!("PASS {name}");
                passed += 1;
            }
            result => {
                failed += 1;
                match result {
                    Err(e) => {
                        // The VM reports host traps at the generated import declaration.
                        // Walk back to the script call instead.
                        let offset = vm
                            .trace()
                            .iter()
                            .map(|frame| frame.span.start)
                            .find(|&start| start < script_len)
                            .unwrap_or(e.span.start);
                        eprintln!("FAIL {name} at {} ({})", location(&source, offset), e.trap);
                    }
                    _ => eprintln!("FAIL {name}: returned false"),
                }
            }
        }
    }
    println!("{passed} passed, {failed} failed");
    if failed != 0 {
        return Err("UI test failure".into());
    }
    if passed == 0 {
        return Err("no matching UI tests".into());
    }
    Ok(())
}

fn location(source: &str, offset: usize) -> String {
    let line = source.as_bytes()[..offset.min(source.len())]
        .iter()
        .filter(|&&b| b == b'\n')
        .count();
    format!(
        "vault.tyl:{}: {}",
        line + 1,
        source.lines().nth(line).unwrap_or_default().trim()
    )
}
