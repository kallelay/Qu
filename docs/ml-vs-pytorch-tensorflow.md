# Qu machine learning vs scikit-learn, PyTorch and TensorFlow

Snapshot 2026-12-05, master `d1dbd03b3`. **How each claim was checked:** "present"
means the name is in `builtins()` of the built engine (1399 names). It does *not*
mean the function was exercised or matches the other framework's numbers; only
rows marked **run** were run. "absent" means the name is not in `builtins()`
(a library function may still be composable from other builtins, see Notes).
Reference versions on the test box: torch 2.12 (CPU timings), TensorFlow/Keras 2.21,
scikit-learn 1.8.

## Tier 1: shallow / classical ML (scikit-learn territory)

| Capability | Qu | Note |
|---|---|---|
| Linear / ridge / lasso / elastic net / OLS | present: `ols_model`, `ridge_model`, `lasso_model`, `elastic_net_model` | `*_model` objects with fit/predict |
| Logistic regression, naive Bayes, SVM, kNN | present: `logistic_model`, `naive_bayes_model`, `svm_model`, `knn_model` | |
| Trees, random forest, gradient boosting, isolation forest | present: `tree_model`, `random_forest_model`, `gradient_boosting_model`, `isolation_forest` | no XGBoost/LightGBM-style GPU boosting |
| Clustering | present: `kmeans_model`, `gmm_model`, `dbscan`, `agglomerative` | absent: spectral clustering, OPTICS |
| Dimensionality reduction | present: `pca_model`, `tsne` | absent: UMAP |
| Gaussian processes | present: `gaussian_process` | |
| Model selection / metrics | present: `cross_val`, `train_test_split`, `stratified_split`, `train_val_test_split`, `confusion_matrix`, `roc_auc`, `roc_curve`, `classification_report`, `precision`, `recall`, `f1`, `log_loss` | absent: grid/random search, pipelines |

Verdict: breadth is close to scikit-learn's core. Depth (solver options,
sparse input, sample weights, calibration) was not audited.

## Tier 2: feed-forward deep learning

| Capability | Qu | PyTorch / Keras |
|---|---|---|
| Layers | `dense_layer`, `dropout_layer`, `sequential`, `mlp_classifier`, `quick_mlp` | far larger layer zoo |
| Activations | `relu`, `sigmoid`, `tanh`, `softmax` | absent: `gelu`, `leaky_relu`, SiLU, ELU |
| Losses | `"mse"`, `"cross_entropy"` (index labels or one-hot, since v0.4.25) | absent: Huber, BCE-with-logits, NLL, cosine, focal |
| Optimizers | `sgd`, `adam`, `adamw`, `adamax`, `nadam`, `rmsprop`, `adagrad`, `adadelta`, `nesterov_sgd` | comparable set |
| LR control | `lr_plateau`, `lr_adaptive` | absent: cosine/step/warmup schedules |
| Autodiff | `grad`, `value_and_grad`, `jacobian`, `hessian`, `param`, `stop_grad`, `check_grads` | comparable core; Qu also has `hessian` built in |
| Training loop extras | `train_loop` | absent: early stopping, data loader / minibatch iterator, gradient clipping, mixed precision |

Verdict: the fundamentals work; ergonomics for real training (minibatching,
schedules, clipping, early stopping) are the gap.

## Tier 3: convolutional and recurrent

| Capability | Qu | Note |
|---|---|---|
| Conv / pooling | `conv`, `conv1d`, `conv2d`, `maxpool2d`, `avgpool2d`, `upsample`, `deconv` | `simple_cnn` is a ready-made classifier. Not composable inside `sequential` yet (BACKLOG) |
| Normalisation | `layer_norm` | absent: batch norm, group norm |
| Recurrent | `gru_cell/forward/init`, `lstm_cell/forward/init`, `simple_rnn_classifier` | no bidirectional, no packed sequences |
| Embeddings | absent | |

## Tier 4: attention and transformers

| Capability | Qu | PyTorch / TF |
|---|---|---|
| Scaled dot-product attention | `scaled_dot_product_attention` | present |
| Multi-head attention | `multi_head_attention` | present |
| Transformer block | `transformer_block(x, weights)`: attention + FFN, residuals, layer norm (forward on an (N, D) matrix) | `nn.TransformerEncoderLayer` / Keras equivalent |
| Positional encodings, causal masks, token embeddings, RoPE | absent | present |
| Pretrained models | `llm_load` present (not exercised here) | Hugging Face ecosystem |
| Training a transformer end to end | not demonstrated | standard |

Verdict: Qu can express the forward pass of a transformer layer; it cannot yet
train a language model without building embeddings, masking and positional
encoding by hand.

## Infrastructure

| | Qu | PyTorch / TF |
|---|---|---|
| GPU | `gpu_matmul`, `device_used`, `gpu_probe_info` (matmul only) | full tensor/autograd on CUDA |
| Model I/O | `save_model`, `load_model` | plus ONNX/SavedModel/TorchScript export (absent in Qu) |
| Interop | `backend="pytorch"` per-call fit (dense+relu only, mse/cross_entropy, sgd/adam), optional libtorch engine | n/a |

## Measured: small MLP training speed (**run**)

2000 x 20 random features, XOR-like binary target, layers 20-64-64-2, full-batch
Adam lr 0.01, 100 epochs, cross-entropy, CPU only, shared machine so +-30% noise.

| Framework | seconds (3 runs) | final loss |
|---|---|---|
| Qu 0.4.x release | 1.02, 0.99, 0.96 | 0.0013 |
| PyTorch 2.12 CPU | 1.91, 1.31, 0.91 | 0.00015 |
| Keras 2.21 CPU (`fit`, batch 2000) | 4.9, 5.0, 5.9 | 0.0003-0.0007 |

At this size Qu is on par with PyTorch and ahead of Keras (whose per-`fit`
overhead dominates). This says nothing about large models, GPU training or
minibatch workloads, where PyTorch/TF's kernels and CUDA backend win by orders
of magnitude. Final losses differ because the initialisations differ; this is
a speed comparison, not an accuracy one.

## What to build next, in order of payoff

1. Minibatching (`batch_size=`), gradient clipping and early stopping in `fit`.
2. `gelu`, `leaky_relu`, Huber/BCE/NLL losses, cosine/warmup LR schedules.
3. `embedding`, positional encoding, causal mask, so a small GPT-style model can train.
4. `batch_norm`; conv/GRU layers composable inside `sequential`.
5. GPU autograd beyond matmul.
