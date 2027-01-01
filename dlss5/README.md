# The DLSS 5 file

Put `nvngx_dlssnr.dll` into this folder before you build. The build then copies it to
`dlss/nvngx_dlssnr.dll` beside `enginehook.exe`, where the program finds it. Without it the
build works too, and DLSS 5 is not there.

The file is not in this repository: it is larger than GitHub takes. `LICENSE.txt`
is that of "Cleaned CUDA NR", the open-source one.

Everything else of DLSS is downloaded by the build ([Building](../docs/building.md#libraries)).
