from importlib.metadata import PackageNotFoundError
from importlib.metadata import version as _version

from vantadb_mem0.vectorstore import OutputData, VantaDBVectorStore

try:
    __version__ = _version("vantadb-mem0")
except PackageNotFoundError:
    __version__ = "0.0.0"

__all__ = ["OutputData", "VantaDBVectorStore", "__version__"]
