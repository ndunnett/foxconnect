import sys
from pathlib import Path

from cargo import Cargo


def measure(*, binary_name: str, project: str | None = None) -> tuple[int, Path]:
    """Build the release binary and return a tuple of its size in bytes and its path."""

    build = Cargo.build(release=True, capture=True, project=project)

    if build.stderr:
        print(build.stderr, file=sys.stderr)
        sys.exit(1)

    if binary := build.get_binary_artifact(binary_name):
        size = binary.stat().st_size
        path = binary.absolute()
        return (size, path)

    msg = f"error: cargo did not report a binary artifact named '{binary_name}'"

    if project:
        msg += f" for project '{project}'"

    print(msg, file=sys.stderr)
    sys.exit(1)


def percent_diff(size: int, baseline_path: Path) -> float | None:
    """Check the record from the last run, calculate the percentage difference in size.
    Returns `None` if the record fails to parse or doesn't exist."""

    try:
        with open(baseline_path, mode="r") as file:
            last = int(file.read().strip())
            diff = float(size - last)
            return round(diff / float(last) * 100, 2)
    except:  # noqa: E722
        return None


def run(*, project: str | None = None, binary_name: str, set_baseline: bool = False) -> None:
    """Captures the final size from building the release binary,
    compares to the last run, and prints results to the terminal."""

    (size, path) = measure(project=project, binary_name=binary_name)
    baseline_path = path.parent / f"{binary_name}_size.txt"
    msg = f"{size / 1000 / 1000:.2f}".rstrip("0").rstrip(".") + " MB"

    if (percent := percent_diff(size, baseline_path)) is not None:
        if percent > 0.0:
            msg += f" (+{percent}%)"
        elif percent < 0.0:
            msg += f" ({percent}%)"
        else:
            msg += " (no change)"

    if set_baseline:
        with open(baseline_path, mode="w") as file:
            file.write(str(size))

    print(msg)
