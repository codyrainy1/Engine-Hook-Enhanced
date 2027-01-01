# The DLSS 5 file

There is nothing to do here: the build downloads the DLSS 5 file from a release page of this
project, checks it, and puts it into `dlss/nvngx_dlssnr.dll` beside `enginehook.exe`. It is not
in the repository because it is larger than GitHub takes. Without a connection the build says
so and works without DLSS 5.

To build with another one, or without the download, put `nvngx_dlssnr.dll` into this folder.

`LICENSE.txt` is the licence of the file, "Cleaned CUDA NR".
