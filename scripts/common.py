import subprocess
import tempfile
import time
from collections.abc import Callable, Iterable
from pathlib import Path


class SubprocessHelper:
    """Run commands, prepending a subclass's binary when one is defined."""

    BINARY: str = ""

    @classmethod
    def _call(
        cls,
        args: Iterable[str],
        *,
        working_dir: Path | None = None,
        timeout: float | None = None,
        checked: bool = True,
        capture: bool = False,
        on_tick: Callable[[subprocess.Popen[bytes], float], None] | None = None,
        broken_stdout: bool = False,
    ) -> subprocess.CompletedProcess[str]:
        """
        Run arguments with inherited output, or capture full decoded output.

        Capture uses temporary files and always reaps the child.
        Poll callbacks and broken stdout simulation require capture to be enabled.
        """

        command = [cls.BINARY, *args] if cls.BINARY else list(args)

        if not capture:
            if on_tick is not None or broken_stdout:
                raise ValueError("callbacks and broken stdout require capture=True")
            return subprocess.run(
                command,
                cwd=working_dir,
                timeout=timeout,
                check=checked,
                stdin=subprocess.DEVNULL,
                text=True,
            )

        with tempfile.TemporaryFile() as stdout, tempfile.TemporaryFile() as stderr:
            process = subprocess.Popen(
                command,
                cwd=working_dir,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE if broken_stdout else stdout,
                stderr=stderr,
            )

            if broken_stdout:
                assert process.stdout is not None
                process.stdout.close()

            start = time.monotonic()

            try:
                while process.poll() is None:
                    elapsed = time.monotonic() - start

                    if timeout is not None and elapsed >= timeout:
                        raise subprocess.TimeoutExpired(command, timeout)

                    if on_tick is not None:
                        on_tick(process, elapsed)
                    time.sleep(0.01)

            except BaseException as error:
                status_before_cleanup = process.poll()

                if status_before_cleanup is None:
                    process.kill()

                process.wait()
                stdout.seek(0)
                stderr.seek(0)
                output, diagnostic = stdout.read(), stderr.read()

                error.child_capture = {  # ty: ignore[missing-attribute]
                    "pid": process.pid,
                    "elapsed_ms": round((time.monotonic() - start) * 1000),
                    "status_before_cleanup": status_before_cleanup,
                    "exit_status": process.returncode,
                    "killed_for_cleanup": status_before_cleanup is None,
                    "reaped": True,
                    "stdout": output.decode("utf-8", "replace"),
                    "stderr": diagnostic.decode("utf-8", "replace"),
                }

                if isinstance(error, subprocess.TimeoutExpired):
                    error.output, error.stderr = output, diagnostic
                else:
                    for name, data in (("stdout", output), ("stderr", diagnostic)):
                        if data:
                            error.add_note(f"{name}:\n{data.decode('utf-8', 'replace')}")

                raise

            finally:
                process.wait()

            stdout.seek(0)
            stderr.seek(0)
            result = subprocess.CompletedProcess(
                command,
                process.returncode,
                stdout.read().decode("utf-8", "replace"),
                stderr.read().decode("utf-8", "replace"),
            )
            result.child_pid = process.pid  # ty: ignore[missing-attribute]

            return result
