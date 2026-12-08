# Stage 1-B 批次队列

> 共 **118** 批，单批上限 40 个函数。
> 由 `tools/remap/plan_batches.py` 生成。状态需手工回填。

## 按模块汇总

| 模块 | 批次 | 函数数 |
|---|---:|---:|
| `Iks2DGrp` | 28 | 841 |
| `Iks3DGrp` | 23 | 776 |
| `GA_chs_window` | 45 | 1581 |
| `IksBase` | 10 | 221 |
| `IksApp` | 6 | 157 |
| `IksSnd` | 6 | 156 |
| **合计** | **118** | **3732** |

## 完整队列

| 批次 | 模块 | 功能域 | 类/虚表 | 函数数 | 黑盒 | 状态 |
|---|---|---|---|---:|---:|---|
| `B001` | `Iks2DGrp` | scene | `2个类合并` | 20 | 0 | pending |
| `B002` | `Iks2DGrp` | input | `3个类合并` | 9 | 0 | pending |
| `B003` | `Iks2DGrp` | ui_window | `2个类合并` | 2 | 0 | pending |
| `B004` | `Iks2DGrp` | render2d | `-` | 40 | 5 | pending |
| `B005` | `Iks2DGrp` | render2d | `-` | 40 | 4 | pending |
| `B006` | `Iks2DGrp` | render2d | `-` | 40 | 0 | pending |
| `B007` | `Iks2DGrp` | render2d | `-` | 40 | 0 | pending |
| `B008` | `Iks2DGrp` | render2d | `-` | 40 | 0 | pending |
| `B009` | `Iks2DGrp` | render2d | `-` | 40 | 0 | pending |
| `B010` | `Iks2DGrp` | render2d | `-` | 40 | 0 | pending |
| `B011` | `Iks2DGrp` | render2d | `-` | 40 | 0 | pending |
| `B012` | `Iks2DGrp` | render2d | `17个类合并` | 38 | 0 | pending |
| `B013` | `Iks2DGrp` | render2d | `vt_62110E30` | 37 | 0 | pending |
| `B014` | `Iks2DGrp` | render2d | `vt_62110ED0` | 37 | 0 | pending |
| `B015` | `Iks2DGrp` | render2d | `vt_62110CC0` | 28 | 0 | pending |
| `B016` | `Iks2DGrp` | render2d | `vt_62110D38` | 28 | 0 | pending |
| `B017` | `Iks2DGrp` | render2d | `vt_62110BC0` | 26 | 0 | pending |
| `B018` | `Iks2DGrp` | render2d | `vt_62110C30` | 26 | 0 | pending |
| `B019` | `Iks2DGrp` | render2d | `2个类合并` | 38 | 0 | pending |
| `B020` | `Iks2DGrp` | render2d | `2个类合并` | 36 | 0 | pending |
| `B021` | `Iks2DGrp` | render2d | `2个类合并` | 30 | 0 | pending |
| `B022` | `Iks2DGrp` | render2d | `3个类合并` | 32 | 0 | pending |
| `B023` | `Iks2DGrp` | render2d | `9个类合并` | 38 | 0 | pending |
| `B024` | `Iks2DGrp` | render2d | `13个类合并` | 39 | 0 | pending |
| `B025` | `Iks2DGrp` | render2d | `14个类合并` | 40 | 0 | pending |
| `B026` | `Iks2DGrp` | battle_3d | `2个类合并` | 14 | 0 | pending |
| `B027` | `Iks2DGrp` | memory | `-` | 1 | 0 | pending |
| `B028` | `Iks2DGrp` | archive | `2个类合并` | 2 | 0 | pending |
| `B029` | `Iks3DGrp` | anim | `4个类合并` | 10 | 0 | pending |
| `B030` | `Iks3DGrp` | battle_3d | `-` | 40 | 1 | pending |
| `B031` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B032` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B033` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B034` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B035` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B036` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B037` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B038` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B039` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B040` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B041` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B042` | `Iks3DGrp` | battle_3d | `-` | 40 | 0 | pending |
| `B043` | `Iks3DGrp` | battle_3d | `-` | 8 | 0 | pending |
| `B044` | `Iks3DGrp` | battle_3d | `vt_10067550` | 26 | 0 | pending |
| `B045` | `Iks3DGrp` | battle_3d | `vt_100694A8` | 26 | 0 | pending |
| `B046` | `Iks3DGrp` | battle_3d | `3个类合并` | 37 | 0 | pending |
| `B047` | `Iks3DGrp` | battle_3d | `7个类合并` | 39 | 0 | pending |
| `B048` | `Iks3DGrp` | battle_3d | `17个类合并` | 40 | 0 | pending |
| `B049` | `Iks3DGrp` | battle_3d | `20个类合并` | 40 | 0 | pending |
| `B050` | `Iks3DGrp` | battle_3d | `18个类合并` | 29 | 0 | pending |
| `B051` | `Iks3DGrp` | memory | `-` | 1 | 0 | pending |
| `B052` | `GA_chs_window` | input | `-` | 29 | 0 | pending |
| `B053` | `GA_chs_window` | input | `11个类合并` | 12 | 0 | pending |
| `B054` | `GA_chs_window` | scene | `2个类合并` | 26 | 0 | pending |
| `B055` | `GA_chs_window` | ui_window | `-` | 40 | 0 | pending |
| `B056` | `GA_chs_window` | ui_window | `-` | 40 | 0 | pending |
| `B057` | `GA_chs_window` | ui_window | `5个类合并` | 31 | 0 | pending |
| `B058` | `GA_chs_window` | audio | `2个类合并` | 19 | 0 | pending |
| `B059` | `GA_chs_window` | script_vm | `-` | 40 | 0 | pending |
| `B060` | `GA_chs_window` | script_vm | `4个类合并` | 39 | 0 | pending |
| `B061` | `GA_chs_window` | battle_3d | `-` | 40 | 28 | pending |
| `B062` | `GA_chs_window` | battle_3d | `-` | 40 | 22 | pending |
| `B063` | `GA_chs_window` | battle_3d | `-` | 40 | 13 | pending |
| `B064` | `GA_chs_window` | battle_3d | `-` | 40 | 1 | pending |
| `B065` | `GA_chs_window` | battle_3d | `-` | 40 | 0 | pending |
| `B066` | `GA_chs_window` | battle_3d | `-` | 40 | 0 | pending |
| `B067` | `GA_chs_window` | battle_3d | `-` | 40 | 0 | pending |
| `B068` | `GA_chs_window` | battle_3d | `-` | 37 | 0 | pending |
| `B069` | `GA_chs_window` | battle_3d | `7个类合并` | 39 | 0 | pending |
| `B070` | `GA_chs_window` | battle_3d | `18个类合并` | 35 | 0 | pending |
| `B071` | `GA_chs_window` | timer | `2个类合并` | 6 | 0 | pending |
| `B072` | `GA_chs_window` | config | `2个类合并` | 2 | 0 | pending |
| `B073` | `GA_chs_window` | archive | `-` | 1 | 0 | pending |
| `B074` | `GA_chs_window` | unknown | `-` | 40 | 34 | pending |
| `B075` | `GA_chs_window` | unknown | `-` | 40 | 22 | pending |
| `B076` | `GA_chs_window` | unknown | `-` | 40 | 20 | pending |
| `B077` | `GA_chs_window` | unknown | `-` | 29 | 20 | pending |
| `B078` | `GA_chs_window` | unknown | `-` | 40 | 19 | pending |
| `B079` | `GA_chs_window` | unknown | `-` | 40 | 15 | pending |
| `B080` | `GA_chs_window` | unknown | `-` | 40 | 13 | pending |
| `B081` | `GA_chs_window` | unknown | `-` | 40 | 11 | pending |
| `B082` | `GA_chs_window` | unknown | `-` | 40 | 10 | pending |
| `B083` | `GA_chs_window` | unknown | `-` | 40 | 3 | pending |
| `B084` | `GA_chs_window` | unknown | `-` | 40 | 1 | pending |
| `B085` | `GA_chs_window` | unknown | `-` | 40 | 0 | pending |
| `B086` | `GA_chs_window` | unknown | `-` | 40 | 0 | pending |
| `B087` | `GA_chs_window` | unknown | `-` | 40 | 0 | pending |
| `B088` | `GA_chs_window` | unknown | `-` | 40 | 0 | pending |
| `B089` | `GA_chs_window` | unknown | `-` | 40 | 0 | pending |
| `B090` | `GA_chs_window` | unknown | `-` | 40 | 0 | pending |
| `B091` | `GA_chs_window` | unknown | `-` | 40 | 0 | pending |
| `B092` | `GA_chs_window` | unknown | `10个类合并` | 39 | 0 | pending |
| `B093` | `GA_chs_window` | unknown | `5个类合并` | 37 | 0 | pending |
| `B094` | `GA_chs_window` | unknown | `13个类合并` | 40 | 0 | pending |
| `B095` | `GA_chs_window` | unknown | `20个类合并` | 40 | 0 | pending |
| `B096` | `GA_chs_window` | unknown | `22个类合并` | 40 | 0 | pending |
| `B097` | `IksBase` | scene | `3个类合并` | 28 | 0 | pending |
| `B098` | `IksBase` | audio | `3个类合并` | 12 | 0 | pending |
| `B099` | `IksBase` | save_load | `LoadToCMem` | 1 | 0 | pending |
| `B100` | `IksBase` | memory | `-` | 40 | 13 | pending |
| `B101` | `IksBase` | memory | `-` | 40 | 4 | pending |
| `B102` | `IksBase` | memory | `-` | 23 | 0 | pending |
| `B103` | `IksBase` | memory | `15个类合并` | 22 | 0 | pending |
| `B104` | `IksBase` | timer | `3个类合并` | 27 | 0 | pending |
| `B105` | `IksBase` | archive | `2个类合并` | 27 | 0 | pending |
| `B106` | `IksBase` | config | `-` | 1 | 0 | pending |
| `B107` | `IksApp` | scene | `-` | 40 | 0 | pending |
| `B108` | `IksApp` | scene | `-` | 40 | 0 | pending |
| `B109` | `IksApp` | scene | `6个类合并` | 40 | 0 | pending |
| `B110` | `IksApp` | scene | `vt_620F7294` | 33 | 0 | pending |
| `B111` | `IksApp` | anim | `2个类合并` | 2 | 0 | pending |
| `B112` | `IksApp` | memory | `-` | 2 | 0 | pending |
| `B113` | `IksSnd` | scene | `-` | 34 | 0 | pending |
| `B114` | `IksSnd` | input | `-` | 1 | 0 | pending |
| `B115` | `IksSnd` | audio | `-` | 40 | 20 | pending |
| `B116` | `IksSnd` | audio | `-` | 40 | 15 | pending |
| `B117` | `IksSnd` | audio | `7个类合并` | 40 | 0 | pending |
| `B118` | `IksSnd` | memory | `-` | 1 | 0 | pending |