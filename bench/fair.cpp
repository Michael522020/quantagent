#include <cstdio>
#include <cstdint>
#include <cmath>
#include <vector>
#include <algorithm>
#include <chrono>
#include <cstddef>
extern "C" void zscale_asm(const double* in, double* out, std::size_t n, const double* params);
using namespace std; using namespace std::chrono;

// C++ 只做缩放（与汇编完全同任务）
static volatile double g_sink;
static void zscale_cpp(const double* v, size_t n, double* out, double mean, double sd){
    for(size_t i=0;i<n;i++) out[i]=(v[i]-mean)/sd;
    g_sink = out[n-1];
}
int main(){
    const size_t N=500, ITERS=200000;
    vector<double> in(N), out(N);
    uint64_t seed=42;
    for(size_t i=0;i<N;i++){ seed=seed*6364136223846793005ULL+1442695040888963407ULL;
        in[i]=(double)((seed>>33)/(double)(1ULL<<31))*100.0; }
    double m=0; for(double x:in) m+=x; m/=N;
    double var=0; for(double x:in) var+=(x-m)*(x-m); var/=(N-1);
    double sd=sqrt(var);
    double prm[2]={m,sd};
    for(int i=0;i<1000;i++){ zscale_cpp(in.data(),N,out.data(),m,sd); zscale_asm(in.data(),out.data(),N,prm); }
    auto t0=steady_clock::now();
    for(size_t i=0;i<ITERS;i++) zscale_cpp(in.data(),N,out.data(),m,sd);
    auto t1=steady_clock::now();
    double c=duration<double,micro>(t1-t0).count();
    auto t2=steady_clock::now();
    for(size_t i=0;i<ITERS;i++){ zscale_asm(in.data(),out.data(),N,prm); g_sink = out[N-1]; }
    auto t3=steady_clock::now();
    double a=duration<double,micro>(t3-t2).count();
    printf("【同任务对比】z-score 缩放 x %zu 次（每次 %zu 元素）:\n", ITERS, N);
    printf("  C++  %7.1f us -> %.4f us/次\n", c, c/ITERS);
    printf("  汇编 %7.1f us -> %.4f us/次\n", a, a/ITERS);
    printf("  → 汇编相对 C++：%.2fx\n", c/a);
    // 与全流程对比
    auto t4=steady_clock::now();
    for(size_t i=0;i<ITERS;i++){
        double mm=0; for(size_t j=0;j<N;j++) mm+=in[j]; mm/=N;
        double vv=0; for(size_t j=0;j<N;j++) vv+=(in[j]-mm)*(in[j]-mm); vv/=(N-1);
        double s2=sqrt(vv); if(s2==0){for(size_t j=0;j<N;j++)out[j]=0;} else for(size_t j=0;j<N;j++) out[j]=(in[j]-mm)/s2;
    }
    auto t5=steady_clock::now();
    double f=duration<double,micro>(t5-t4).count();
    printf("\n【参照】C++ 全流程（含求和+方差+sqrt）: %.1f us -> %.4f us/次\n", f, f/ITERS);
    printf("→ 端到端 z-score：汇编省掉的部分只是均值方差计算，占 %.1f%%\n", (1.0-a/f)*100);
    return 0;
}
