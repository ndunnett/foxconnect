import json
import subprocess
from collections.abc import Iterable
from pathlib import Path
from typing import Any

from common import SubprocessHelper


class CargoBuildTrace:
    """Parsed messages from a Cargo build command stdout trace."""

    args: dict[str, Any]
    messages: list[dict[str, Any]]
    stdout: str | None
    stderr: str | None
    return_code: int

    def __init__(
        self,
        completed_process: subprocess.CompletedProcess[str],
        args: dict[str, Any],
        is_json: bool = True,
    ) -> None:
        self.args = args

        if is_json:
            self.messages = [json.loads(line) for line in completed_process.stdout.splitlines()]
            self.stdout = None
        else:
            self.messages = []
            self.stdout = completed_process.stdout or None

        self.stderr = completed_process.stderr or None
        self.return_code = completed_process.returncode

    def get_binary_artifact(self, name: str) -> Path | None:
        """Return the executable path for the named binary from Cargo JSON messages."""

        for message in self.messages:
            if message.get("reason") != "compiler-artifact":
                continue

            target = message.get("target")

            if not isinstance(target, dict) or not isinstance(target.get("kind"), list):
                raise TypeError("invalid artifact target")

            if target.get("name") == name and "bin" in target["kind"]:
                executable = message.get("executable")

                if executable is not None and not isinstance(executable, str):
                    raise ValueError("invalid executable")

                if executable:
                    return Path(executable)

        return None


class Cargo(SubprocessHelper):
    """Query Cargo and build workspace packages with consistent defaults."""

    BINARY: str = "cargo"

    @staticmethod
    def version() -> str:
        """Return Cargo's version string."""
        return Cargo._call(("--version",), capture=True).stdout.strip()

    @staticmethod
    def build(
        project: str | None = None,
        bin: str | None = None,
        target: str | None = None,
        target_dir: Path | None = None,
        working_dir: Path | None = None,
        lib: bool = False,
        features: Iterable[str] = (),
        quiet: bool = True,
        locked: bool = True,
        release: bool = False,
        json_format: bool = True,
        timeout: int | None = None,
        checked: bool = True,
        capture: bool = False,
        **kwargs: dict[str, Any],
    ) -> CargoBuildTrace:
        """Build a package, optionally selecting its target, profile, and output format."""

        if lib and bin is not None:
            raise ValueError("cannot build bin and lib in one call")

        args = ["build"]

        if project is not None:
            args.extend(("-p", project))

        if lib:
            args.append("--lib")

        if bin is not None:
            args.extend(("--bin", bin))

        enabled_features = ",".join(features)
        if enabled_features:
            args.extend(("--features", enabled_features))

        if target is not None:
            args.extend(("--target", target))

        if target_dir is not None:
            args.extend(("--target-dir", str(target_dir)))

        if release:
            args.append("--release")

        if quiet:
            args.append("--quiet")

        if locked:
            args.append("--locked")

        if json_format:
            args.append("--message-format=json-render-diagnostics")

        return CargoBuildTrace(
            Cargo._call(
                args,
                working_dir=working_dir,
                timeout=timeout,
                checked=checked,
                capture=capture,
            ),
            kwargs,
            json_format,
        )
