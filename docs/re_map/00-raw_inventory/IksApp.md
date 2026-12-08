# IksApp — Stage 0 清单（IDA 权威）

> 由 `tools/remap/build.py` 生成。数据源：IDA 9.1 idalib + capstone。
> `kind=business` 为待命名目标；`library` 为 FLIRT 识别的库/CRT（跳过）。

## 概况

| 项 | 值 |
|---|---|
| 二进制 | `D:\ga\IksApp.dll` |
| ImageBase | `0x620e0000` |
| MD5 | `aba85c0ae0c47ee6835c5132c070798a` |
| 函数总数 | **662** |
| business | **157** |
| └ `sub_*` 待命名 | **48** |
| └ 其中 ≥24B | **39** |
| library (FLIRT) | 353 |
| thunk | 152 |
| 虚表 | 3 个 / 77 槽 |
| 伪虚表(导出名表) | 2 |
| 调用边 | 900 |
| 无调用者(根) | 299 |

## 类/子系统聚类（Stage 1 批次依据）

| 类 / 虚表 | 业务函数 | 待命名 |
|---|---:|---:|
| `vt_620F7294` | 33 | 1 |
| `vt_620F7398` | 14 | 1 |
| `CAppFrame` | 2 | 0 |
| `tagAppCreateState` | 2 | 0 |
| `tagD3DAppCreateState` | 2 | 0 |
| `CD3DFrame` | 2 | 0 |

## 业务函数清单

| VA | 大小 | 现名 | 类 | 虚表槽 | 字符串线索 |
|---|---:|---|---|---|---|
| `0x620E1000` | 162 | `??0CAppFrame@@IAE@XZ` | `CAppFrame` |  | `MSWHEEL_ROLLMSG` |
| `0x620E10D0` | 87 | `sub_620E10D0` | `vt_620F7294` | `off_620F7294[0x04]` |  |
| `0x620E1130` | 105 | `??1CAppFrame@@MAE@XZ` | `CAppFrame` |  |  |
| `0x620E11A0` | 60 | `?InitModulePath@CAppFrame@@AAEXXZ` | `` |  |  |
| `0x620E11E0` | 252 | `?Create@CAppFrame@@UAEJPAUtagAppCreateState@@@Z` | `vt_620F7294` | `off_620F7294[0x78]` |  |
| `0x620E12E0` | 49 | `??0tagAppCreateState@@QAE@XZ` | `tagAppCreateState` |  |  |
| `0x620E1320` | 155 | `?Run@CAppFrame@@UAEJXZ` | `vt_620F7294` | `off_620F7294[0x7c]` |  |
| `0x620E13C0` | 22 | `??4tagAppCreateState@@QAEAAU0@ABU0@@Z` | `tagAppCreateState` |  |  |
| `0x620E13E0` | 33 | `?WndProc@CAppFrame@@CGJPAUHWND__@@IIJ@Z` | `` |  |  |
| `0x620E1410` | 797 | `?MsgProc@CAppFrame@@EAEJPAUHWND__@@IIJ@Z` | `vt_620F7294` | `off_620F7294[0x00]` |  |
| `0x620E1870` | 3 | `?OnApp@CAppFrame@@MAEXIIJ@Z` | `vt_620F7294` | `off_620F7294[0x08]` |  |
| `0x620E1880` | 3 | `?OnChar@CAppFrame@@MAEXDJ@Z` | `vt_620F7294` | `off_620F7294[0x0c]` |  |
| `0x620E1890` | 4 | `?OnClose@CAppFrame@@MAEHXZ` | `vt_620F7294` | `off_620F7294[0x10]` |  |
| `0x620E18A0` | 3 | `?OnCommand@CAppFrame@@MAEXIJ@Z` | `vt_620F7294` | `off_620F7294[0x14]` |  |
| `0x620E18B0` | 5 | `?OnCreate@CAppFrame@@MAEHPAUHWND__@@PAUtagCREATESTRUCTA@@@Z` | `vt_620F7294` | `off_620F7294[0x18]` |  |
| `0x620E18C0` | 1 | `?OnDestroy@CAppFrame@@MAEXXZ` | `vt_620F7294` | `off_620F7294[0x1c]` |  |
| `0x620E18D0` | 3 | `?OnDisplayChange@CAppFrame@@MAEXKKK@Z` | `vt_620F7294` | `off_620F7294[0x20]` |  |
| `0x620E18E0` | 3 | `?OnDropFiles@CAppFrame@@MAEXI@Z` | `vt_620F7294` | `off_620F7294[0x24]` |  |
| `0x620E18F0` | 3 | `?OnEndSession@CAppFrame@@MAEXH@Z` | `vt_620F7294` | `off_620F7294[0x28]` |  |
| `0x620E1900` | 3 | `?OnKeyDown@CAppFrame@@MAEXHJ@Z` | `vt_620F7294` | `off_620F7294[0x2c]` |  |
| `0x620E1910` | 3 | `?OnKeyUp@CAppFrame@@MAEXHJ@Z` | `vt_620F7294` | `off_620F7294[0x30]` |  |
| `0x620E1920` | 3 | `?OnLButtonDblClk@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x34]` |  |
| `0x620E1930` | 3 | `?OnLButtonDown@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x38]` |  |
| `0x620E1940` | 3 | `?OnLButtonUp@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x3c]` |  |
| `0x620E1950` | 3 | `?OnMButtonUp@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x40]` |  |
| `0x620E1960` | 3 | `?OnMButtonDblClk@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x44]` |  |
| `0x620E1970` | 3 | `?OnMButtonDown@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x48]` |  |
| `0x620E1980` | 3 | `?OnMouseWheel@CAppFrame@@MAEXIFUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x4c]` |  |
| `0x620E1990` | 3 | `?OnMouseMove@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x50]` |  |
| `0x620E19A0` | 1 | `?OnPaint@CAppFrame@@MAEXXZ` | `vt_620F7294` | `off_620F7294[0x54]` |  |
| `0x620E19B0` | 6 | `?OnQueryEndSession@CAppFrame@@MAEHXZ` | `vt_620F7294` | `off_620F7294[0x58]` |  |
| `0x620E19C0` | 6 | `?OnQueryOpen@CAppFrame@@MAEHXZ` | `vt_620F7294` | `off_620F7294[0x5c]` |  |
| `0x620E19D0` | 3 | `?OnRButtonDblClk@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x60]` |  |
| `0x620E19E0` | 3 | `?OnRButtonDown@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x64]` |  |
| `0x620E19F0` | 3 | `?OnRButtonUp@CAppFrame@@MAEXIUtagPOINT@@@Z` | `vt_620F7294` | `off_620F7294[0x68]` |  |
| `0x620E1A00` | 3 | `?OnSysKeyDown@CAppFrame@@MAEXHJ@Z` | `vt_620F7294` | `off_620F7294[0x6c]` |  |
| `0x620E1A10` | 3 | `?OnSysKeyUp@CAppFrame@@MAEXHJ@Z` | `vt_620F7294` | `off_620F7294[0x70]` |  |
| `0x620E1A20` | 3 | `?OnUser@CAppFrame@@MAEXIIJ@Z` | `vt_620F7294` | `off_620F7294[0x74]` |  |
| `0x620E1A30` | 14 | `??BCAppFrame@@QBEPAUHWND__@@XZ` | `` |  |  |
| `0x620E1A40` | 4 | `?GetModulePath@CAppFrame@@QBEPBDXZ` | `` |  |  |
| `0x620E1A50` | 4 | `?GetLastError@CAppFrame@@QBEKXZ` | `` |  |  |
| `0x620E1A60` | 10 | `?SetLastError@CAppFrame@@QBEXK@Z` | `` |  |  |
| `0x620E1A70` | 20 | `?PostClose@CAppFrame@@UBEXXZ` | `vt_620F7294` | `off_620F7294[0x80]` |  |
| `0x620E1A90` | 3 | `?CheckWheelMessage@CAppFrame@@IAEXI@Z` | `` |  |  |
| `0x620E1AA0` | 14 | `?SetActiveWindow@CAppFrame@@QBEPAUHWND__@@XZ` | `` |  |  |
| `0x620E1AB0` | 21 | `?GetClientRect@CAppFrame@@QBEHPAUtagRECT@@@Z` | `` |  |  |
| `0x620E1AD0` | 21 | `?GetWindowRect@CAppFrame@@QBEHPAUtagRECT@@@Z` | `` |  |  |
| `0x620E1AF0` | 26 | `?GetWindowTextA@CAppFrame@@QBEHPADH@Z` | `` |  |  |
| `0x620E1B10` | 14 | `?IsIconic@CAppFrame@@QBEHXZ` | `` |  |  |
| `0x620E1B20` | 42 | `?SetWindowPos@CAppFrame@@QBEHPAUHWND__@@HHI@Z` | `` |  |  |
| `0x620E1B50` | 21 | `?SetWindowTextA@CAppFrame@@QBEHPBD@Z` | `` |  |  |
| `0x620E1B70` | 31 | `?PostMessageA@CAppFrame@@QBEHIIJ@Z` | `` |  |  |
| `0x620E1B90` | 31 | `?SendMessageA@CAppFrame@@QBEJIIJ@Z` | `` |  |  |
| `0x620E1BB0` | 38 | `?SetIcon@CAppFrame@@QBEPAUHICON__@@PAU2@H@Z` | `` |  |  |
| `0x620E1BE0` | 14 | `?DrawMenuBar@CAppFrame@@QBEHXZ` | `` |  |  |
| `0x620E1BF0` | 14 | `?GetMenu@CAppFrame@@QBEPAUHMENU__@@XZ` | `` |  |  |
| `0x620E1C00` | 21 | `?GetSystemMenu@CAppFrame@@QBEPAUHMENU__@@H@Z` | `` |  |  |
| `0x620E1C20` | 21 | `?SetMenu@CAppFrame@@QBEHPAUHMENU__@@@Z` | `` |  |  |
| `0x620E1C40` | 14 | `?SetCapture@CAppFrame@@QBEPAUHWND__@@XZ` | `` |  |  |
| `0x620E1C60` | 21 | `?ClientToScreen@CAppFrame@@QBEHPAUtagPOINT@@@Z` | `` |  |  |
| `0x620E1C80` | 21 | `?ScreenToClient@CAppFrame@@QBEHPAUtagPOINT@@@Z` | `` |  |  |
| `0x620E1CA0` | 14 | `?GetDC@CAppFrame@@QBEPAUHDC__@@XZ` | `` |  |  |
| `0x620E1CB0` | 21 | `?ReleaseDC@CAppFrame@@QBEHPAUHDC__@@@Z` | `` |  |  |
| `0x620E1CD0` | 56 | `??0tagD3DAppCreateState@@QAE@XZ` | `tagD3DAppCreateState` |  |  |
| `0x620E1D10` | 22 | `??4tagD3DAppCreateState@@QAEAAU0@ABU0@@Z` | `tagD3DAppCreateState` |  |  |
| `0x620E1D30` | 15 | `?Is@CD3DFrame@@ABEKK@Z` | `` |  |  |
| `0x620E1D40` | 21 | `?Set@CD3DFrame@@ABEXK@Z` | `` |  |  |
| `0x620E1D60` | 23 | `?Reset@CD3DFrame@@ABEXK@Z` | `` |  |  |
| `0x620E1D80` | 8 | `?ConfirmDevice@CD3DFrame@@MAEHABU_D3DCAPS8@@KW4_D3DFORMAT@@@Z` | `vt_620F7398` | `off_620F7398[0x84]` |  |
| `0x620E1D90` | 3 | `?OnInitApp@CD3DFrame@@MAEJXZ` | `vt_620F7398` | `off_620F7398[0x88]` |  |
| `0x620E1DA0` | 3 | `?OnInitDevice@CD3DFrame@@MAEJXZ` | `vt_620F7398` | `off_620F7398[0x8c]` |  |
| `0x620E1DB0` | 3 | `?OnValidateDevice@CD3DFrame@@MAEJXZ` | `vt_620F7398` | `off_620F7398[0x90]` |  |
| `0x620E1DC0` | 5 | `?OnUpdateFrame@CD3DFrame@@MAEJM@Z` | `vt_620F7398` | `off_620F7398[0x94]` |  |
| `0x620E1DD0` | 3 | `?OnScene@CD3DFrame@@MAEJXZ` | `vt_620F7398` | `off_620F7398[0x98]` |  |
| `0x620E1DE0` | 3 | `?OnInvalidateDevice@CD3DFrame@@MAEJXZ` | `vt_620F7398` | `off_620F7398[0x9c]` |  |
| `0x620E1DF0` | 3 | `?OnDeleteDevice@CD3DFrame@@MAEJXZ` | `vt_620F7398` | `off_620F7398[0xa0]` |  |
| `0x620E1E00` | 3 | `?OnCleanupApp@CD3DFrame@@MAEJXZ` | `vt_620F7398` | `off_620F7398[0xa4]` |  |
| `0x620E1E10` | 5 | `?OnIntervalEvent@CD3DFrame@@MAEJK@Z` | `vt_620F7398` | `off_620F7398[0xa8]` |  |
| `0x620E1E20` | 7 | `?GetD3D@CD3DFrame@@QBEPAUIDirect3D8@@XZ` | `` |  |  |
| `0x620E1E30` | 7 | `?GetD3DDevice@CD3DFrame@@QBEPAUIDirect3DDevice8@@XZ` | `` |  |  |
| `0x620E1E40` | 7 | `?GetCurrentFPS@CD3DFrame@@QBEMXZ` | `` |  |  |
| `0x620E1E50` | 25 | `?IsGDISurfaceFront@CD3DFrame@@QBEHXZ` | `` |  |  |
| `0x620E1E70` | 35 | `?Present@CD3DFrame@@ABEJXZ` | `` |  |  |
| `0x620E1EA0` | 85 | `?PresentGDISurface@CD3DFrame@@QBEXXZ` | `` |  |  |
| `0x620E1F00` | 51 | `?GetDeviceClearParam@CD3DFrame@@QBEXPAK0PAM0@Z` | `` |  |  |
| `0x620E1F40` | 322 | `??0CD3DFrame@@IAE@XZ` | `CD3DFrame` |  |  |
| `0x620E20B0` | 87 | `sub_620E20B0` | `vt_620F7398` | `off_620F7398[0x04]` |  |
| `0x620E2110` | 284 | `??1CD3DFrame@@UAE@XZ` | `CD3DFrame` |  | `CD3DFrame::dtor
` |
| `0x620E2310` | 571 | `?Create@CD3DFrame@@QAEJPAUtagD3DAppCreateState@@@Z` | `` |  |  |
| `0x620E2550` | 34 | `?LoadCursorA@CD3DFrame@@QAEJPBD@Z` | `` |  |  |
| `0x620E2580` | 3099 | `?EnumDevice@CD3DFrame@@AAEJXZ` | `` |  | ` : %d x %d (fmt:%d, stenci` |
| `0x620E3290` | 53 | `sub_620E3290` | `` |  |  |
| `0x620E32D0` | 52 | `sub_620E32D0` | `` |  |  |
| `0x620E3310` | 86 | `sub_620E3310` | `` |  |  |
| `0x620E3370` | 125 | `sub_620E3370` | `` |  |  |
| `0x620E33F0` | 130 | `sub_620E33F0` | `` |  |  |
| `0x620E3480` | 82 | `sub_620E3480` | `` |  |  |
| `0x620E36C0` | 182 | `?FindDepthStencilFormat@CD3DFrame@@AAEHIW4_D3DDEVTYPE@@W4_D3DFORMAT@@PAW43@@Z` | `` |  |  |
| `0x620E3780` | 308 | `?ResetPresentParam@CD3DFrame@@IAEJXZ` | `` |  |  |
| `0x620E3960` | 631 | `?InitDevice@CD3DFrame@@AAEJXZ` | `` |  |  |
| `0x620E3BE0` | 541 | `sub_620E3BE0` | `` |  |  |
| `0x620E3E50` | 343 | `?ToggleScreenMode@CD3DFrame@@IAEJXZ` | `` |  |  |
| `0x620E3FB0` | 164 | `?ResetScreenMode@CD3DFrame@@IAEJXZ` | `` |  |  |
| `0x620E4060` | 237 | `?ResetDevice@CD3DFrame@@IAEJXZ` | `` |  |  |
| `0x620E4150` | 20 | `?ForceWindowed@CD3DFrame@@AAEJXZ` | `` |  |  |
| `0x620E4170` | 243 | `?CleanupDevice@CD3DFrame@@AAEXXZ` | `` |  | `CD3DFrame::CleanupDevice -` |
| `0x620E4270` | 430 | `?UpdateFrame@CD3DFrame@@AAEJXZ` | `` |  |  |
| `0x620E4420` | 217 | `?AdjustWindow@CD3DFrame@@AAEJXZ` | `` |  |  |
| `0x620E4500` | 13 | `?IsFullScreen@CD3DFrame@@QBEHXZ` | `` |  |  |
| `0x620E4510` | 38 | `?PostClose@CD3DFrame@@UBEXXZ` | `vt_620F7398` | `off_620F7398[0x80]` |  |
| `0x620E4540` | 114 | `?SetDeviceClearParam@CD3DFrame@@QBEJKKMK@Z` | `` |  |  |
| `0x620E45C0` | 477 | `?Run@CD3DFrame@@UAEJXZ` | `vt_620F7398` | `off_620F7398[0x7c]` |  |
| `0x620E47A0` | 359 | `?IntervalEvent@CD3DFrame@@AAEJXZ` | `` |  |  |
| `0x620E4910` | 36 | `?Pause@CD3DFrame@@QBEXH@Z` | `` |  |  |
| `0x620E4940` | 22 | `?GetCurrentSurfaceNo@CD3DFrame@@IBEJXZ` | `` |  |  |
| `0x620E4960` | 121 | `?RenderScene@CD3DFrame@@AAEJXZ` | `` |  |  |
| `0x620E49E0` | 1804 | `?MsgProc@CD3DFrame@@EAEJPAUHWND__@@IIJ@Z` | `vt_620F7398` | `off_620F7398[0x00]` | `--------------------------` · `--------------------------` |
| `0x620E5570` | 56 | `sub_620E5570` | `` |  |  |
| `0x620E55B0` | 33 | `sub_620E55B0` | `` |  |  |
| `0x620E55E0` | 56 | `sub_620E55E0` | `` |  |  |
| `0x620E5650` | 19 | `sub_620E5650` | `` |  |  |
| `0x620E56D0` | 14 | `sub_620E56D0` | `` |  |  |
| `0x620E56E0` | 12 | `sub_620E56E0` | `` |  |  |
| `0x620E5A00` | 14 | `sub_620E5A00` | `` |  |  |
| `0x620E5A10` | 835 | `sub_620E5A10` | `` |  |  |
| `0x620E5EE0` | 198 | `sub_620E5EE0` | `` |  |  |
| `0x620E5FB0` | 19 | `sub_620E5FB0` | `` |  |  |
| `0x620E5FD0` | 774 | `sub_620E5FD0` | `` |  |  |
| `0x620E62E0` | 199 | `sub_620E62E0` | `` |  |  |
| `0x620E6420` | 412 | `sub_620E6420` | `` |  |  |
| `0x620E65D0` | 46 | `sub_620E65D0` | `` |  |  |
| `0x620E6EA0` | 521 | `sub_620E6EA0` | `` |  |  |
| `0x620E7220` | 27 | `sub_620E7220` | `` |  |  |
| `0x620E7240` | 37 | `sub_620E7240` | `` |  |  |
| `0x620E72C0` | 17 | `sub_620E72C0` | `` |  |  |
| `0x620E74D0` | 385 | `sub_620E74D0` | `` |  |  |
| `0x620E7840` | 17 | `sub_620E7840` | `` |  |  |
| `0x620E7860` | 29 | `sub_620E7860` | `` |  |  |
| `0x620E7B30` | 733 | `sub_620E7B30` | `` |  |  |
| `0x620E7E10` | 78 | `sub_620E7E10` | `` |  |  |
| `0x620E8530` | 286 | `sub_620E8530` | `` |  |  |
| `0x620E8810` | 412 | `sub_620E8810` | `` |  |  |
| `0x620E8B60` | 10 | `sub_620E8B60` | `` |  |  |
| `0x620E8B70` | 167 | `sub_620E8B70` | `` |  |  |
| `0x620E8C20` | 36 | `sub_620E8C20` | `` |  |  |
| `0x620E8C50` | 35 | `sub_620E8C50` | `` |  |  |
| `0x620E8C80` | 26 | `_DllMain@12` | `` |  | `IksApp.dll - (c) 2002 Ikus` |
| `0x620E8CA0` | 61 | `sub_620E8CA0` | `` |  |  |
| `0x620E8CE0` | 84 | `sub_620E8CE0` | `` |  |  |
| `0x620E906E` | 16 | `sub_620E906E` | `` |  |  |
| `0x620EB871` | 45 | `sub_620EB871` | `` |  |  |
| `0x620ECB26` | 324 | `sub_620ECB26` | `` |  |  |
| `0x620ECD82` | 87 | `sub_620ECD82` | `` |  |  |
| `0x620ECDD9` | 69 | `sub_620ECDD9` | `` |  |  |
| `0x620ECE1E` | 520 | `sub_620ECE1E` | `` |  |  |
| `0x620ED026` | 292 | `sub_620ED026` | `` |  |  |
| `0x620ED14A` | 169 | `sub_620ED14A` | `` |  |  |