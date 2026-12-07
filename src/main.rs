//! Compiles one function that returns 42 with cranelift-jit and reports
//! whether `finalize_definitions` returns `Ok`, returns `Err`, or panics.
//!
//! Usage: cranelift-jit-panic-reproduction <system|arena> [refuse-exec-gain]
//!
//! `arena` uses `ArenaMemoryProvider`; `system` uses the default provider.
//! `refuse-exec-gain` first calls `prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN)`
//! (Linux 6.3 or later), so the kernel refuses to make memory executable.

use cranelift_codegen::ir::{types, AbiParam, InstBuilder};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{ArenaMemoryProvider, JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, Linkage, Module};

const PR_SET_MDWE: libc::c_int = 65;
const PR_MDWE_REFUSE_EXEC_GAIN: libc::c_ulong = 1;

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let provider = arguments.get(1).map(String::as_str).unwrap_or("system");
    if arguments.iter().any(|argument| argument == "refuse-exec-gain") {
        let status = unsafe { libc::prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN, 0, 0, 0) };
        assert_eq!(status, 0, "prctl(PR_SET_MDWE): {}", std::io::Error::last_os_error());
    }
    match std::panic::catch_unwind(|| compile_and_call(provider)) {
        Ok(Ok(answer)) => println!("RESULT {provider}: Ok, the compiled function returned {answer}"),
        Ok(Err(error)) => println!("RESULT {provider}: Err, finalize_definitions returned {error}"),
        Err(_) => println!("RESULT {provider}: PANIC inside finalize_definitions"),
    }
}

fn compile_and_call(provider: &str) -> Result<i64, String> {
    let mut flags = settings::builder();
    flags.set("use_colocated_libcalls", "false").unwrap();
    flags.set("is_pic", "false").unwrap();
    let target = cranelift_native::builder().unwrap();
    let isa = target.finish(settings::Flags::new(flags)).unwrap();
    let mut jit_builder = JITBuilder::with_isa(isa, default_libcall_names());
    if provider == "arena" {
        let arena = ArenaMemoryProvider::new_with_size(1 << 20).unwrap();
        jit_builder.memory_provider(Box::new(arena));
    }
    let mut module = JITModule::new(jit_builder);

    let mut context = module.make_context();
    context.func.signature.returns.push(AbiParam::new(types::I64));
    let function_id = module
        .declare_function("answer", Linkage::Export, &context.func.signature)
        .map_err(|error| error.to_string())?;
    let frontend_config = module.target_config();
    let mut builder_context = FunctionBuilderContext::new();
    let mut function_builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
    let entry = function_builder.create_block();
    function_builder.switch_to_block(entry);
    function_builder.seal_block(entry);
    let answer = function_builder.ins().iconst(types::I64, 42);
    function_builder.ins().return_(&[answer]);
    function_builder.finalize(frontend_config);
    module
        .define_function(function_id, &mut context)
        .map_err(|error| error.to_string())?;
    module.clear_context(&mut context);

    module
        .finalize_definitions()
        .map_err(|error| format!("{error:?}"))?;
    let code = module.get_finalized_function(function_id);
    let compiled: extern "C" fn() -> i64 = unsafe { std::mem::transmute(code) };
    Ok(compiled())
}
