from importlib.metadata import PackageNotFoundError
from importlib.metadata import version as _version

from vantadb_haystack.vectorstore import VantaDBDocumentStore

try:
    __version__ = _version("vantadb-haystack")
except PackageNotFoundError:
    __version__ = "0.0.0"

__all__ = ["VantaDBDocumentStore", "__version__"]
