#define _POSIX_C_SOURCE 200809L
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <string.h>
#define N 8192u
#define BATCH 262144u
static volatile uint64_t src[N], dst[N];
static double seconds(clockid_t id){struct timespec t;clock_gettime(id,&t);return t.tv_sec+t.tv_nsec/1e9;}
static uint64_t rng(uint64_t x){x^=x<<13;x^=x>>7;x^=x<<17;return x;}
int main(int argc,char **argv){
 if(argc!=2)return 2;
 const char *mode=argv[1]; uint64_t x=0x123456789abcdefULL, transitions=0, checksum=0;
 for(unsigned i=0;i<N;i++){
   x=rng(x);
   if(!strcmp(mode,"constant"))src[i]=0;
   else if(!strcmp(mode,"alternate"))src[i]=(i&1)?UINT64_MAX:0;
   else if(!strcmp(mode,"random"))src[i]=x;
   else if(!strcmp(mode,"idle"))src[i]=0;
   else return 2;
 }
 for(unsigned i=0;i<N;i++) transitions+=__builtin_popcountll(src[i]^src[(i+N-1)&(N-1)]);
 double t0=seconds(CLOCK_MONOTONIC),c0=seconds(CLOCK_PROCESS_CPUTIME_ID); uint64_t n=0;
 if(!strcmp(mode,"idle")){struct timespec req={0,650000000};nanosleep(&req,NULL);}
 else do {
   for(unsigned j=0;j<BATCH;j++){unsigned k=j&(N-1);dst[k]=src[k];}
   n+=BATCH;
 }while(seconds(CLOCK_MONOTONIC)-t0<0.65);
 double cpu=seconds(CLOCK_PROCESS_CPUTIME_ID)-c0,wall=seconds(CLOCK_MONOTONIC)-t0;
 for(unsigned i=0;i<N;i++){checksum^=dst[i];if(n&&dst[i]!=src[i])return 3;}
 printf("{\"mode\":\"%s\",\"wall_s\":%.9f,\"cpu_s\":%.9f,\"copies\":%llu,\"data_toggles_per_word\":%.6f,\"checksum\":\"%016llx\"}\n",mode,wall,cpu,(unsigned long long)n,(double)transitions/N,(unsigned long long)checksum);
}
