from importlib.metadata import PackageNotFoundError
from importlib.metadata import version as _version

from vantadb_letta.vectorstore import VantaDBVectorStore

try:
    __version__ = _version("vantadb-letta")
except PackageNotFoundError:
    __version__ = "0.0.0"

__all__ = ["VantaDBVectorStore", "__version__"]
