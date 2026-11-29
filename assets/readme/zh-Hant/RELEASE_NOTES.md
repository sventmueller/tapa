## 影像

Tapa 現在可以顯示命令列程式的影像：支援動畫和 Unicode 預留位置的 kitty 圖形協定、Sixel 以及 iTerm2 內嵌影像。`kitten icat`、`timg`、`chafa` 和 `img2sixel` 等工具無需設定即可使用。影像檔案在 Tapa 隔離的解碼器中解碼。

## 字形、3D 物件和 3D 檢視

程式可以透過 Glyph Protocol 註冊自己的圖示，並透過 Ratty Graphics Protocol 在終端機中放置 3D 模型（OBJ、STL、glTF）。新指令「切換 3D 檢視」會以正交或透視 3D 方式顯示終端機，或將它顯示在莫比烏斯帶上。

## 通知和狀態

程式可以傳送含按鈕的 macOS 通知，並在側邊欄中顯示進度。

## 效能

多色輸出明顯更快，較長的歷史記錄會保留所有顏色，新視窗會以設定的列數開啟。
