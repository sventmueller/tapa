## 图像

Tapa 现在可以显示命令行程序中的图像：支持动画和 Unicode 占位符的 kitty 图形协议、Sixel 以及 iTerm2 内联图像。`kitten icat`、`timg`、`chafa` 和 `img2sixel` 等工具无需设置即可使用。图像文件在 Tapa 隔离的解码器中解码。

## 字形、3D 对象和 3D 视图

程序可以通过 Glyph Protocol 注册自己的图标，并通过 Ratty Graphics Protocol 在终端中放置 3D 模型（OBJ、STL、glTF）。新命令“切换 3D 视图”会以正交或透视 3D 方式显示终端，或将其显示在莫比乌斯带上。

## 通知和状态

程序可以发送带按钮的 macOS 通知，并在边栏中显示其进度。

## 性能

多色输出明显更快，较长的历史记录会保留全部颜色，新窗口会以设定的行数打开。
