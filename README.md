# cranelift-jit: panics where `finalize_definitions` promises an error

`JITModule::finalize_definitions` is documented as "Returns ModuleError in case of allocation or syscall failure". This program shows two cases where it panics instead, on aarch64 Linux with `cranelift-jit` 0.135.11:

- a refused `membarrier` call panics in `pipeline_flush_mt().expect("Failed pipeline flush")`, with the default system memory provider and with `ArenaMemoryProvider`;
- a refused change to read-execute panics with `ArenaMemoryProvider`, where the system provider returns an error.

The program compiles one function that returns 42 and reports whether `finalize_definitions` returns `Ok`, returns `Err` or panics.

## Run it

It needs an aarch64 Linux kernel, 6.3 or later, for `PR_SET_MDWE`. Docker on an Apple Silicon Mac provides one.

```bash
docker build -t cranelift-jit-panic-reproduction .
docker run --rm cranelift-jit-panic-reproduction system
docker run --rm --security-opt seccomp=refuse-membarrier.json cranelift-jit-panic-reproduction system
docker run --rm --security-opt seccomp=refuse-membarrier.json cranelift-jit-panic-reproduction arena
docker run --rm cranelift-jit-panic-reproduction system refuse-exec-gain
docker run --rm cranelift-jit-panic-reproduction arena refuse-exec-gain
```

- `refuse-membarrier.json` is a seccomp profile that allows every system call except `membarrier`, which fails with `ENOSYS`.
- `refuse-exec-gain` makes the program call `prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN)` first, so the kernel refuses to make memory executable.

## Results

Run on 2026-12-07 with Docker 29.9.2 on Apple Silicon (kernel 6.18.60, aarch64), image `rust:1.95-slim`, `cranelift-jit` 0.135.11 (`Cargo.lock`).

| Provider | Container | Result |
| --- | --- | --- |
| system | default seccomp profile | `Ok`, returns 42 |
| arena | default seccomp profile | `Ok`, returns 42 |
| system | `membarrier` refused | panic at `memory/system.rs:107`: `Failed pipeline flush: Os { code: 38, kind: Unsupported, message: "Function not implemented" }` |
| arena | `membarrier` refused | panic at `memory/arena.rs:193`, same message |
| system | executable memory refused | `Err(Backend(unable to make memory readable+executable … Permission denied (os error 13)))` |
| arena | executable memory refused | panic at `memory/arena.rs:57`: `unable to set memory protection for jit memory segment: Backend(… Permission denied (os error 13))` |

The same `expect` calls are on upstream `main` at `26f6ca575e` and in 0.131.3, 0.132.3 and 0.138.1. A third, `clear_cache(..).expect("Failed cache clear")` in `memory/mod.rs`, can fail on Windows (`FlushInstructionCache`); it is not reproduced here.
