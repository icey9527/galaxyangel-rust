// Ghidra 无头脚本：按函数地址输出反编译 / 反汇编 / 数据
// @category Analysis
// @runtime Java
//
// 用法（由 tools/ghidra_query.py 调用）：
//   analyzeHeadless <proj> <name> -process <file> -noanalysis
//     -postScript ghidra_query.java <addr> <mode> [count]
//
// mode: dec | dis | data | xrefs | vtable
//
// 输出一律以 "### " 前缀标出，便于外层脚本剥离 Ghidra 噪声日志。

import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.mem.*;
import ghidra.program.model.symbol.*;
import ghidra.program.model.data.*;

public class ghidra_query extends GhidraScript {

    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length < 2) {
            println("### ERR 参数不足：<addr> <mode> [count]");
            return;
        }
        long addrVal = Long.decode(args[0]);
        String mode = args[1];
        int count = args.length > 2 ? Integer.parseInt(args[2]) : 0;

        Address addr = toAddr(addrVal);
        if (addr == null) {
            println("### ERR 地址无效");
            return;
        }

        switch (mode) {
            case "dec":   doDec(addr); break;
            case "dis":   doDis(addr, count); break;
            case "data":  doData(addr, count); break;
            case "xrefs": doXrefs(addr); break;
            case "vtable": doVtable(addr, count); break;
            default: println("### ERR 未知 mode: " + mode);
        }
    }

    // ---- 反编译 ----
    private void doDec(Address addr) throws Exception {
        Function f = getFunctionAt(addr);
        if (f == null) f = getFunctionContaining(addr);
        if (f == null) { println("### ERR 该地址不在任何函数内"); return; }

        DecompInterface di = new DecompInterface();
        di.openProgram(currentProgram);
        DecompileResults res = di.decompileFunction(f, 120, monitor);
        if (res == null || !res.decompileCompleted()) {
            println("### ERR 反编译失败: " + (res == null ? "null" : res.getErrorMessage()));
            return;
        }
        String c = res.getDecompiledFunction().getC();
        println("### FUNC " + f.getName() + " @ " + f.getEntryPoint());
        for (String line : c.split("\n")) {
            println("### " + line);
        }
    }

    // ---- 反汇编 ----
    private void doDis(Address addr, int count) throws Exception {
        Function f = getFunctionAt(addr);
        Address start = (f != null) ? f.getEntryPoint() : addr;
        Address end = (f != null) ? f.getBody().getMaxAddress() : addr.add(0x200);
        if (f != null) println("### FUNC " + f.getName() + " @" + start);

        Listing lst = currentProgram.getListing();
        InstructionIterator it = lst.getInstructions(start, true);
        int n = 0;
        while (it.hasNext()) {
            Instruction ins = it.next();
            if (ins.getAddress().compareTo(end) > 0) break;
            println("### 0x" + ins.getAddress() + ": " + ins.toString());
            n++;
            if (count > 0 && n >= count) { println("### ...(截断)"); break; }
        }
    }

    // ---- 读数据 ----
    private void doData(Address addr, int count) throws Exception {
        int n = (count > 0) ? count : 16;
        Memory mem = currentProgram.getMemory();
        println("### DATA @" + addr + "  " + n + " dwords");
        for (int i = 0; i < n; i++) {
            Address a = addr.add(i * 4L);
            try {
                int v = mem.getInt(a);
                long u = v & 0xFFFFFFFFL;
                float f = Float.intBitsToFloat(v);
                String s = "";
                // 若像指针，尝试取字符串
                if (u >= 0x400000L && u < 0x800000L) {
                    try {
                        Address pa = toAddr(u);
                        Data d = getDataAt(pa);
                        if (d != null && d.hasStringValue()) s = " \"" + d.getValue() + "\"";
                    } catch (Exception ignore) {}
                }
                println(String.format("### +0x%03X  0x%s = 0x%08X (%d)  float=%.9g%s",
                        i * 4, a, u, u, f, s));
            } catch (Exception e) {
                println("### +0x" + Integer.toHexString(i * 4) + " 读取失败");
                break;
            }
        }
    }

    // ---- 交叉引用 ----
    private void doXrefs(Address addr) throws Exception {
        println("### XREFS to " + addr);
        ReferenceIterator it = currentProgram.getReferenceManager().getReferencesTo(addr);
        int n = 0;
        while (it.hasNext()) {
            Reference r = it.next();
            Address from = r.getFromAddress();
            Function f = getFunctionContaining(from);
            println("### from " + from + "  [" + (f == null ? "?" : f.getName()) + "]  " + r.getReferenceType());
            if (++n > 200) { println("### ...(>200)"); break; }
        }
        if (n == 0) println("### （无）");
    }

    // ---- 读 vtable（连续函数指针）----
    private void doVtable(Address addr, int count) throws Exception {
        int n = (count > 0) ? count : 16;
        Memory mem = currentProgram.getMemory();
        println("### VTABLE @" + addr);
        for (int i = 0; i < n; i++) {
            Address a = addr.add(i * 4L);
            int v;
            try { v = mem.getInt(a); } catch (Exception e) { break; }
            long u = v & 0xFFFFFFFFL;
            String name = "";
            Function f = null;
            try {
                Address fa = toAddr(u);
                f = getFunctionAt(fa);
                if (f != null) name = " -> " + f.getName();
                else name = " -> (0x" + Long.toHexString(u) + ")";
            } catch (Exception ignore) {}
            println("### [" + (i / 4) + "] +0x" + Integer.toHexString(i * 4) +
                    " 0x" + Long.toHexString(u) + name);
        }
    }
}
