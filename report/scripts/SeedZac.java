// Seed the two Cortex-M3 images and map their SRAM and USB peripheral window.
// @category Firmware
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.lang.Register;
import ghidra.program.model.symbol.SourceType;
import java.math.BigInteger;

public class SeedZac extends GhidraScript {
    void seed(long raw, String name) throws Exception {
        long entry = raw & ~1L;
        if ((raw & 1) == 0 || entry < 0x08000000L || entry >= 0x0800d434L) return;
        Address a = toAddr(entry);
        if (getInstructionAt(a) == null) {
            Register thumb = currentProgram.getRegister("TMode");
            currentProgram.getProgramContext().setValue(thumb,a,a,BigInteger.ONE);
            disassemble(a);
        }
        if (getInstructionAt(a) != null && getFunctionAt(a) == null) createFunction(a,name);
    }
    public void run() throws Exception {
        println("Language " + currentProgram.getLanguageID());
        currentProgram.getMemory().createUninitializedBlock("SRAM",toAddr(0x20000000),0x5000,false);
        currentProgram.getMemory().createUninitializedBlock("APB_AHB",toAddr(0x40000000),0x30000,false);
        currentProgram.getMemory().createUninitializedBlock("CORTEX_SYSTEM",toAddr(0xe0000000L),0x100000,false);
        for (long base : new long[]{0x08000000L,0x08005000L}) {
            String prefix = base == 0x08000000L ? "boot" : "app";
            for(int i=1;i<59;i++) seed(Integer.toUnsignedLong(getInt(toAddr(base+4*i))),prefix+"_vector_"+i);
            for (int off : new int[]{0xec,0xf8,0x11c,0x13c,0x140}) {
                if ((base == 0x08005000L && off>=0x13c) || (base == 0x08000000L && off==0x11c)) continue;
                seed(off==0xec ? base+off+1 : Integer.toUnsignedLong(getInt(toAddr(base+off))),null);
            }
        }
        // Callback pointers recovered from both startup scatter tables (scatter.py).
        long[] entries={0x08000e89L,0x08000eb9L,0x0800174dL,0x08006199L,0x080061c9L,0x080079cbL,0x08001c7dL};
        for(long entry : entries) seed(entry,null);
    }
}
