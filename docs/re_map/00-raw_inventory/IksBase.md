# IksBase — Stage 0 清单（IDA 权威）

> 由 `tools/remap/build.py` 生成。数据源：IDA 9.1 idalib + capstone。
> `kind=business` 为待命名目标；`library` 为 FLIRT 识别的库/CRT（跳过）。

## 概况

| 项 | 值 |
|---|---|
| 二进制 | `D:\ga\IksBase.dll` |
| ImageBase | `0x62000000` |
| MD5 | `590838520d36b4ecb3e99e67e368bb63` |
| 函数总数 | **925** |
| business | **221** |
| └ `sub_*` 待命名 | **118** |
| └ 其中 ≥24B | **98** |
| library (FLIRT) | 572 |
| thunk | 132 |
| 虚表 | 14 个 / 21 槽 |
| 伪虚表(导出名表) | 4 |
| 调用边 | 1542 |
| 无调用者(根) | 302 |

## 类/子系统聚类（Stage 1 批次依据）

| 类 / 虚表 | 业务函数 | 待命名 |
|---|---:|---:|
| `CIdxRead` | 4 | 0 |
| `CMem` | 4 | 0 |
| `CMMTimer` | 4 | 0 |
| `vt_620274BC` | 3 | 3 |
| `CIpfRead` | 2 | 0 |
| `CLog` | 2 | 0 |
| `CTimeCounter` | 2 | 0 |
| `vt_620274DC` | 2 | 2 |
| `vt_620274EC` | 2 | 2 |
| `vt_62026244` | 1 | 1 |
| `vt_62026288` | 1 | 1 |
| `InstallIPFProc` | 1 | 0 |
| `UnInstallIPFProc` | 1 | 0 |
| `LoadToCMem` | 1 | 0 |
| `vt_620262E0` | 1 | 1 |
| `Logging` | 1 | 0 |
| `FlushDebugStr` | 1 | 0 |
| `ZCompFn2Fn` | 1 | 0 |
| `ZUncompFn2Fn` | 1 | 0 |
| `ZUncompressFn2Mem` | 1 | 0 |
| `ZUncompressMem2CMem` | 1 | 0 |
| `ZUncompressMem2Mem` | 1 | 0 |
| `vt_6202758C` | 1 | 1 |

## 业务函数清单

| VA | 大小 | 现名 | 类 | 虚表槽 | 字符串线索 |
|---|---:|---|---|---|---|
| `0x62001000` | 38 | `??0CIdxRead@@QAE@XZ` | `CIdxRead` |  |  |
| `0x62001050` | 84 | `sub_62001050` | `vt_62026244` | `off_62026244[0x00]` |  |
| `0x620010B0` | 489 | `??0CIdxRead@@QAE@ABV0@@Z` | `CIdxRead` |  |  |
| `0x620012A0` | 569 | `??4CIdxRead@@QAEAAV0@ABV0@@Z` | `CIdxRead` |  |  |
| `0x620014E0` | 122 | `??1CIdxRead@@UAE@XZ` | `CIdxRead` |  |  |
| `0x62001560` | 2315 | `?Open@CIdxRead@@QAEHPBD@Z` | `` |  |  |
| `0x62001E70` | 62 | `sub_62001E70` | `` |  |  |
| `0x62001EB0` | 289 | `sub_62001EB0` | `` |  |  |
| `0x62001FE0` | 47 | `sub_62001FE0` | `` |  |  |
| `0x62002010` | 66 | `sub_62002010` | `` |  |  |
| `0x62002060` | 64 | `sub_62002060` | `` |  |  |
| `0x620020A0` | 47 | `sub_620020A0` | `` |  |  |
| `0x620022B0` | 398 | `?OpenFinalized@CIdxRead@@IAEHABVCMem@@@Z` | `` |  |  |
| `0x62002440` | 131 | `?Close@CIdxRead@@QAEXXZ` | `` |  |  |
| `0x620024D0` | 239 | `?OpenSection@CIdxRead@@QBEHPBD@Z` | `` |  |  |
| `0x620025C0` | 230 | `?impl_GetStrFromIdx@CIdxRead@@IBEPBDHPAK@Z` | `` |  |  |
| `0x620026B0` | 111 | `?GetStrFromIdx@CIdxRead@@QBEHHPADK@Z` | `` |  |  |
| `0x62002720` | 271 | `?impl_GetStrFromKey@CIdxRead@@IBEPBDPBDPAK@Z` | `` |  |  |
| `0x62002830` | 111 | `?GetStrFromKey@CIdxRead@@QBEHPBDPADK@Z` | `` |  |  |
| `0x620028A0` | 109 | `?GetIntFromIdx@CIdxRead@@QBEHH@Z` | `` |  |  |
| `0x62002910` | 109 | `?GetIntFromKey@CIdxRead@@QBEHPBD@Z` | `` |  |  |
| `0x62002980` | 19 | `sub_62002980` | `` |  |  |
| `0x62002B60` | 588 | `sub_62002B60` | `` |  |  |
| `0x62002DC0` | 52 | `sub_62002DC0` | `` |  |  |
| `0x62002E00` | 33 | `sub_62002E00` | `` |  |  |
| `0x62002E30` | 829 | `sub_62002E30` | `` |  |  |
| `0x62003170` | 12 | `?Is@CIdxRead@@IBEKK@Z` | `` |  |  |
| `0x62003180` | 15 | `?Set@CIdxRead@@IBEXK@Z` | `` |  |  |
| `0x620031C0` | 17 | `?Reset@CIdxRead@@IBEXK@Z` | `` |  |  |
| `0x620031E0` | 10 | `?SetLastError@CIdxRead@@IBEXK@Z` | `` |  |  |
| `0x620031F0` | 14 | `sub_620031F0` | `` |  |  |
| `0x62003200` | 8 | `?ResetLastError@CIdxRead@@IBEXXZ` | `` |  |  |
| `0x62003210` | 4 | `?GetLastError@CIdxRead@@QBEKXZ` | `` |  |  |
| `0x62003220` | 18 | `?CloseSection@CIdxRead@@QBEXXZ` | `` |  |  |
| `0x62003240` | 28 | `?GetStrFromIdx@CIdxRead@@QBEPBDH@Z` | `` |  |  |
| `0x620034A0` | 28 | `?GetStrFromKey@CIdxRead@@QBEPBDPBD@Z` | `` |  |  |
| `0x620034C0` | 10 | `?SetLastError@CIpfRead@@IAEXK@Z` | `` |  |  |
| `0x620034D0` | 8 | `?ResetLastError@CIpfRead@@IAEXXZ` | `` |  |  |
| `0x620034E0` | 4 | `?GetLastError@CIpfRead@@QAEKXZ` | `` |  |  |
| `0x62003500` | 14 | `??0CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ` | `` |  |  |
| `0x62003510` | 8 | `??1CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ` | `` |  |  |
| `0x62003520` | 22 | `??4CRITICAL_SECTIONEX@AdmCMem@@QAEAAU01@ABU01@@Z` | `` |  |  |
| `0x62003540` | 10 | `?SetLastError@CMem@@AAEXK@Z` | `` |  |  |
| `0x62003550` | 8 | `?ResetLastError@CMem@@AAEXXZ` | `` |  |  |
| `0x62003560` | 4 | `?GetPtr@CMem@@QBEPAXXZ` | `` |  |  |
| `0x62003570` | 4 | `?GetSize@CMem@@QBEIXZ` | `` |  |  |
| `0x62003580` | 4 | `?GetLastError@CMem@@QBEKXZ` | `` |  |  |
| `0x620035C0` | 14 | `sub_620035C0` | `` |  |  |
| `0x62004810` | 27 | `sub_62004810` | `` |  |  |
| `0x62004950` | 27 | `sub_62004950` | `` |  |  |
| `0x62004A70` | 23 | `sub_62004A70` | `` |  |  |
| `0x62004A90` | 24 | `sub_62004A90` | `` |  |  |
| `0x62004AB0` | 23 | `sub_62004AB0` | `` |  |  |
| `0x62004AD0` | 24 | `sub_62004AD0` | `` |  |  |
| `0x62004AF0` | 34 | `sub_62004AF0` | `` |  |  |
| `0x62004B20` | 432 | `sub_62004B20` | `` |  |  |
| `0x62004CD0` | 758 | `sub_62004CD0` | `` |  |  |
| `0x62004FD0` | 43 | `sub_62004FD0` | `` |  |  |
| `0x62005000` | 201 | `sub_62005000` | `` |  |  |
| `0x620050D0` | 367 | `sub_620050D0` | `` |  |  |
| `0x62005240` | 112 | `?MakeFileID@AdmIpfRead@@YAKPBD@Z` | `` |  |  |
| `0x620052B0` | 378 | `sub_620052B0` | `` |  |  |
| `0x62005440` | 295 | `sub_62005440` | `` |  |  |
| `0x620058F0` | 104 | `sub_620058F0` | `` |  |  |
| `0x62005970` | 78 | `sub_62005970` | `` |  |  |
| `0x620059C0` | 22 | `sub_620059C0` | `` |  |  |
| `0x620059E0` | 55 | `sub_620059E0` | `` |  |  |
| `0x62005A20` | 45 | `sub_62005A20` | `` |  |  |
| `0x62005A50` | 39 | `sub_62005A50` | `` |  |  |
| `0x62005BA0` | 227 | `sub_62005BA0` | `` |  |  |
| `0x62005C90` | 459 | `sub_62005C90` | `` |  |  |
| `0x62005E60` | 230 | `sub_62005E60` | `` |  |  |
| `0x62005F50` | 108 | `sub_62005F50` | `` |  |  |
| `0x62006040` | 35 | `sub_62006040` | `` |  |  |
| `0x620060F0` | 105 | `sub_620060F0` | `` |  |  |
| `0x62006160` | 151 | `??0CIpfRead@@QAE@PBD@Z` | `CIpfRead` |  |  |
| `0x62006220` | 84 | `sub_62006220` | `vt_62026288` | `off_62026288[0x00]` |  |
| `0x62006280` | 127 | `??1CIpfRead@@UAE@XZ` | `CIpfRead` |  |  |
| `0x62006300` | 252 | `?OpenIPF@CIpfRead@@QAEHPBD@Z` | `` |  |  |
| `0x62006400` | 153 | `?CloseIPF@CIpfRead@@QAEHXZ` | `` |  |  |
| `0x620064A0` | 167 | `?OpenInternalFile@CIpfRead@@QAEPAUtagInternalFile@AdmIpfRead@@PBD@Z` | `` |  |  |
| `0x62006550` | 108 | `?CloseInternalFile@CIpfRead@@QAEHPAUtagInternalFile@AdmIpfRead@@@Z` | `` |  |  |
| `0x620065C0` | 103 | `?LockInternalFile@CIpfRead@@QAEPAXPAUtagInternalFile@AdmIpfRead@@PAH@Z` | `` |  |  |
| `0x62006630` | 94 | `?UnlockInternalFile@CIpfRead@@QAEXPAUtagInternalFile@AdmIpfRead@@@Z` | `` |  |  |
| `0x62006690` | 123 | `?ReadInternalFile@CIpfRead@@QAEHPAUtagInternalFile@AdmIpfRead@@PAXKPAK@Z` | `` |  |  |
| `0x62006710` | 118 | `?SetInternalFilePointer@CIpfRead@@QAEHPAUtagInternalFile@AdmIpfRead@@HH@Z` | `` |  |  |
| `0x62006790` | 62 | `?GetInternalFileSize@CIpfRead@@QAEKPAUtagInternalFile@AdmIpfRead@@@Z` | `` |  |  |
| `0x620067D0` | 59 | `?GetInternalFilePointer@CIpfRead@@QAEJPAUtagInternalFile@AdmIpfRead@@@Z` | `` |  |  |
| `0x62006810` | 60 | `?EnumEntry@CIpfRead@@IAEPAUtagFileEntry@AdmIpfRead@@I@Z` | `` |  |  |
| `0x62006850` | 41 | `?GetNumFileEntry@CIpfRead@@IAEIXZ` | `` |  |  |
| `0x62006880` | 84 | `?InstallIPFProc@@YAHXZ` | `InstallIPFProc` |  |  |
| `0x620068E0` | 445 | `?UnInstallIPFProc@@YAXXZ` | `UnInstallIPFProc` |  |  |
| `0x62006AA0` | 193 | `pIOProc` | `` |  |  |
| `0x62006F60` | 147 | `sub_62006F60` | `` |  |  |
| `0x62007280` | 166 | `sub_62007280` | `` |  |  |
| `0x62007330` | 213 | `sub_62007330` | `` |  |  |
| `0x62007410` | 169 | `sub_62007410` | `` |  |  |
| `0x62007500` | 70 | `sub_62007500` | `` |  |  |
| `0x62007550` | 357 | `?LoadToCMem@@YAKPBDPAVCMem@@@Z` | `LoadToCMem` |  |  |
| `0x62007820` | 279 | `sub_62007820` | `` |  |  |
| `0x62007960` | 282 | `sub_62007960` | `` |  |  |
| `0x62007AE0` | 816 | `sub_62007AE0` | `` |  |  |
| `0x62007E20` | 14 | `sub_62007E20` | `` |  |  |
| `0x620088B0` | 14 | `sub_620088B0` | `` |  |  |
| `0x62008FC0` | 156 | `sub_62008FC0` | `` |  |  |
| `0x62009060` | 264 | `sub_62009060` | `` |  |  |
| `0x62009D20` | 27 | `sub_62009D20` | `` |  |  |
| `0x62009DE0` | 27 | `sub_62009DE0` | `` |  |  |
| `0x6200A080` | 58 | `sub_6200A080` | `` |  |  |
| `0x6200A0C0` | 17 | `sub_6200A0C0` | `` |  |  |
| `0x6200A0E0` | 29 | `sub_6200A0E0` | `` |  |  |
| `0x6200A100` | 23 | `sub_6200A100` | `` |  |  |
| `0x6200A4B0` | 116 | `?Open@CLog@@AAEJPBD@Z` | `` |  |  |
| `0x6200A530` | 67 | `sub_6200A530` | `` |  |  |
| `0x6200A580` | 30 | `?Close@CLog@@AAEJXZ` | `` |  |  |
| `0x6200A5A0` | 33 | `??0CLog@@QAE@XZ` | `CLog` |  |  |
| `0x6200A5D0` | 38 | `??1CLog@@QAE@XZ` | `CLog` |  |  |
| `0x6200A600` | 30 | `?SetLogFileName@CLog@@QAEJPBD@Z` | `` |  |  |
| `0x6200A620` | 86 | `?Logging@CLog@@QAEJPBD@Z` | `` |  |  |
| `0x6200A680` | 18 | `?Flush@CLog@@SAXXZ` | `` |  |  |
| `0x6200A7B0` | 10 | `sub_6200A7B0` | `` |  |  |
| `0x6200A7C0` | 12 | `sub_6200A7C0` | `` |  |  |
| `0x6200A800` | 62 | `??0CMem@@QAE@XZ` | `CMem` |  |  |
| `0x6200A860` | 84 | `sub_6200A860` | `vt_620262E0` | `off_620262E0[0x00]` |  |
| `0x6200A8C0` | 180 | `??0CMem@@QAE@ABV0@@Z` | `CMem` |  |  |
| `0x6200A980` | 173 | `??4CMem@@QAEAAV0@ABV0@@Z` | `CMem` |  |  |
| `0x6200AA30` | 105 | `??1CMem@@UAE@XZ` | `CMem` |  |  |
| `0x6200AAA0` | 249 | `?Alloc@CMem@@QAEPAXI@Z` | `` |  |  |
| `0x6200ABA0` | 228 | `?Free@CMem@@QAEXXZ` | `` |  |  |
| `0x6200B630` | 27 | `sub_6200B630` | `` |  |  |
| `0x6200B700` | 23 | `sub_6200B700` | `` |  |  |
| `0x6200BAF0` | 181 | `sub_6200BAF0` | `` |  |  |
| `0x6200BBB0` | 29 | `StartAddress` | `` |  |  |
| `0x6200BBD0` | 183 | `sub_6200BBD0` | `` |  |  |
| `0x6200BC90` | 45 | `sub_6200BC90` | `` |  |  |
| `0x6200BCC0` | 68 | `sub_6200BCC0` | `` |  |  |
| `0x6200C3E0` | 195 | `??0CMMTimer@@QAE@XZ` | `CMMTimer` |  |  |
| `0x6200C4B0` | 205 | `??0CMMTimer@@QAE@ABV0@@Z` | `CMMTimer` |  |  |
| `0x6200C580` | 17 | `??4CMMTimer@@QAEAAV0@ABV0@@Z` | `CMMTimer` |  |  |
| `0x6200C5A0` | 81 | `??1CMMTimer@@QAE@XZ` | `CMMTimer` |  |  |
| `0x6200C600` | 59 | `?SetTimerEvent@CMMTimer@@QAEPAXPAUHWND__@@IIJKH@Z` | `` |  |  |
| `0x6200C640` | 39 | `?SetTimerEvent@CMMTimer@@QAEPAXKH@Z` | `` |  |  |
| `0x6200C670` | 51 | `?ResetEventTime@CMMTimer@@QAEHPAXK@Z` | `` |  |  |
| `0x6200C6B0` | 46 | `?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z` | `` |  |  |
| `0x6200C6E0` | 25 | `?ForceSignalEvent@CMMTimer@@QAEXPAX@Z` | `` |  |  |
| `0x6200C700` | 34 | `?GetEventHandle@CMMTimer@@QAEPAXPAX@Z` | `` |  |  |
| `0x6200C730` | 14 | `sub_6200C730` | `` |  |  |
| `0x6200CDD0` | 9 | `?SetLastError@CMMTimer@@AAEXK@Z` | `` |  |  |
| `0x6200CDE0` | 7 | `?ResetLastError@CMMTimer@@AAEXXZ` | `` |  |  |
| `0x6200CDF0` | 3 | `?GetLastError@CMMTimer@@QBEKXZ` | `` |  |  |
| `0x6200CE80` | 14 | `?Is@CTimeCounter@@ABEKK@Z` | `` |  |  |
| `0x6200CE90` | 21 | `?Set@CTimeCounter@@AAEXK@Z` | `` |  |  |
| `0x6200CEB0` | 23 | `?Reset@CTimeCounter@@AAEXK@Z` | `` |  |  |
| `0x6200D140` | 6 | `?Start@CTimeCounter@@QAEXXZ` | `` |  |  |
| `0x6200D150` | 7 | `?Reset@CTimeCounter@@QAEXXZ` | `` |  |  |
| `0x6200D160` | 7 | `?Stop@CTimeCounter@@QAEXXZ` | `` |  |  |
| `0x6200D170` | 7 | `?GetTime@CTimeCounter@@QAEMXZ` | `` |  |  |
| `0x6200D180` | 7 | `?GetElapsedTime@CTimeCounter@@QAEMXZ` | `` |  |  |
| `0x6200D190` | 7 | `?GetAbsoluteTime@CTimeCounter@@QAEMXZ` | `` |  |  |
| `0x6200D1A0` | 4 | `?GetTimerType@CTimeCounter@@QBE?AW4CTIMECOUNTER_TYPE@@XZ` | `` |  |  |
| `0x6200D1B0` | 27 | `?SetDefaultTimerType@CTimeCounter@@SAHW4CTIMECOUNTER_TYPE@@@Z` | `` |  |  |
| `0x6200D1D0` | 11 | `??_FCTimeCounter@@QAEXXZ` | `` |  |  |
| `0x6200D2A0` | 27 | `sub_6200D2A0` | `` |  |  |
| `0x6200D320` | 17 | `sub_6200D320` | `` |  |  |
| `0x6200D350` | 60 | `sub_6200D350` | `` |  |  |
| `0x6200D390` | 29 | `sub_6200D390` | `` |  |  |
| `0x6200D5B0` | 29 | `sub_6200D5B0` | `` |  |  |
| `0x6200D5D0` | 55 | `sub_6200D5D0` | `` |  |  |
| `0x6200D610` | 71 | `sub_6200D610` | `` |  |  |
| `0x6200D660` | 45 | `sub_6200D660` | `` |  |  |
| `0x6200D690` | 69 | `sub_6200D690` | `` |  |  |
| `0x6200D6E0` | 82 | `sub_6200D6E0` | `` |  |  |
| `0x6200D740` | 35 | `sub_6200D740` | `` |  |  |
| `0x6200D770` | 27 | `??0CTimeCounter@@QAE@W4CTIMECOUNTER_TYPE@@@Z` | `CTimeCounter` |  |  |
| `0x6200D790` | 10 | `??1CTimeCounter@@QAE@XZ` | `CTimeCounter` |  |  |
| `0x6200D7A0` | 283 | `?CreateTimer@CTimeCounter@@AAEPAVCTimer@AdmTimer@@W4CTIMECOUNTER_TYPE@@@Z` | `` |  |  |
| `0x6200D8C0` | 61 | `?Logging@@YAXPBD@Z` | `Logging` |  |  |
| `0x6200D910` | 18 | `?FlushDebugStr@@YAXXZ` | `FlushDebugStr` |  |  |
| `0x6200D930` | 10 | `sub_6200D930` | `` |  |  |
| `0x6200D940` | 666 | `sub_6200D940` | `` |  |  |
| `0x6200DBE0` | 138 | `sub_6200DBE0` | `` |  |  |
| `0x6200DC70` | 110 | `sub_6200DC70` | `` |  |  |
| `0x6200DCE0` | 26 | `_DllMain@12` | `` |  | `IksBase.dll - (c) 2002 Iku` |
| `0x6200DD00` | 61 | `sub_6200DD00` | `` |  |  |
| `0x6200DD40` | 84 | `sub_6200DD40` | `` |  |  |
| `0x6200DDA0` | 61 | `sub_6200DDA0` | `` |  |  |
| `0x6200DDE0` | 84 | `sub_6200DDE0` | `` |  |  |
| `0x6200DE40` | 66 | `sub_6200DE40` | `` |  |  |
| `0x6200DE90` | 90 | `sub_6200DE90` | `` |  |  |
| `0x6200DEF0` | 66 | `sub_6200DEF0` | `` |  |  |
| `0x6200DF40` | 88 | `sub_6200DF40` | `` |  |  |
| `0x6200DFA0` | 66 | `sub_6200DFA0` | `` |  |  |
| `0x6200DFF0` | 88 | `sub_6200DFF0` | `` |  |  |
| `0x6200E050` | 66 | `sub_6200E050` | `` |  |  |
| `0x6200E0A0` | 88 | `sub_6200E0A0` | `` |  |  |
| `0x620156E0` | 613 | `?ZCompFn2Fn@@YAHPBD0H@Z` | `ZCompFn2Fn` |  |  |
| `0x62015950` | 662 | `?ZUncompFn2Fn@@YAHPBD0@Z` | `ZUncompFn2Fn` |  |  |
| `0x62015BF0` | 685 | `?ZUncompressFn2Mem@@YAHPADPAPAEPAH@Z` | `ZUncompressFn2Mem` |  |  |
| `0x62015EA0` | 346 | `?ZUncompressMem2CMem@@YAHQAEHAAVCMem@@@Z` | `ZUncompressMem2CMem` |  |  |
| `0x62016000` | 367 | `?ZUncompressMem2Mem@@YAHQAEHPAPAEPAH@Z` | `ZUncompressMem2Mem` |  |  |
| `0x620162F9` | 100 | `sub_620162F9` | `` |  |  |
| `0x6201635D` | 13 | `sub_6201635D` | `vt_620274BC` | `off_620274BC[0x04]` |  |
| `0x6201636A` | 29 | `sub_6201636A` | `vt_620274DC` | `off_620274DC[0x08]` |  |
| `0x620163C4` | 28 | `sub_620163C4` | `vt_620274DC` | `off_620274DC[0x00]` |  |
| `0x620163E0` | 93 | `sub_620163E0` | `` |  |  |
| `0x6201647A` | 29 | `sub_6201647A` | `vt_620274BC` | `off_620274BC[0x08]` |  |
| `0x62016497` | 28 | `sub_62016497` | `vt_620274BC` | `off_620274BC[0x00]` |  |
| `0x620164B3` | 24 | `sub_620164B3` | `` |  |  |
| `0x62016562` | 29 | `sub_62016562` | `vt_620274EC` | `off_620274EC[0x08]` |  |
| `0x6201657F` | 28 | `sub_6201657F` | `vt_620274EC` | `off_620274EC[0x00]` |  |
| `0x6201659B` | 24 | `sub_6201659B` | `` |  |  |
| `0x620176C7` | 16 | `sub_620176C7` | `` |  |  |
| `0x6201886F` | 28 | `sub_6201886F` | `vt_6202758C` | `off_6202758C[0x00]` |  |
| `0x62018931` | 22 | `sub_62018931` | `` |  |  |
| `0x620189F3` | 11 | `sub_620189F3` | `` |  |  |
| `0x6201A537` | 45 | `sub_6201A537` | `` |  |  |
| `0x6201B7EC` | 324 | `sub_6201B7EC` | `` |  |  |
| `0x6201BA48` | 87 | `sub_6201BA48` | `` |  |  |
| `0x6201BA9F` | 69 | `sub_6201BA9F` | `` |  |  |
| `0x6201BCEC` | 292 | `sub_6201BCEC` | `` |  |  |
| `0x6201BE10` | 169 | `sub_6201BE10` | `` |  |  |