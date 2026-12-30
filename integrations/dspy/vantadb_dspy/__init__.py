from importlib.metadata import PackageNotFoundError
from importlib.metadata import version as _version

from vantadb_dspy.vectorstore import VantaDBRetriever

try:
    __version__ = _version("vantadb-dspy")
except PackageNotFoundError:
    __version__ = "0.0.0"

__all__ = ["VantaDBRetriever", "__version__"]
