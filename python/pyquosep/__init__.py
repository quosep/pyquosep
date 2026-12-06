"""Python SDK package for Quosep.

Component APIs live in their corresponding subpackages:
pyquosep.qci, pyquosep.qsim, and pyquosep.qplanner.
"""

from importlib.metadata import PackageNotFoundError, version

try:
    __version__ = version("pyquosep")
except PackageNotFoundError:
    __version__ = "0+unknown"

__all__ = ["__version__"]
