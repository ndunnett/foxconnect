"""Contains the d3-graphviz distribution files."""

import importlib.resources
from importlib.resources.abc import Traversable

__all__ = ("d3graphviz_node_modules",)


def d3graphviz_node_modules() -> Traversable:
    """Return a traversable to the `node_modules` directory for d3-graphviz distribution files."""
    return importlib.resources.files("pyd3graphviz") / "node_modules"
