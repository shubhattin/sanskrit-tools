declare namespace Bun {
  interface Subprocess<In = any, Out = any, Err = any> {
    stdin: { write(data: string | Uint8Array): number; flush(): Promise<void>; end(): void };
    stdout: ReadableStream<Uint8Array>;
    exited: Promise<number>;
  }
  function spawn(
    cmd: string[],
    opts?: { cwd?: string; stdin?: string; stdout?: string; stderr?: string }
  ): Subprocess;
  function spawnSync(cmd: string[]): { exitCode: number; stdout: Buffer; stderr: Buffer };
  function sleep(ms: number): Promise<void>;
}

interface ImportMeta {
  dir: string;
}
